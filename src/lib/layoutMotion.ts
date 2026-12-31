














type MotionItem = {
  el: HTMLElement;
  parent: number;
  x: number;
  y: number;
};

type BaselineBox = {
  x: number;
  y: number;
};

type OriginalTranslate = {
  value: string;
  priority: string;
};

type LayoutBaseline = {
  main: HTMLElement;
  root: Element | null;
  boxes: Map<HTMLElement, BaselineBox>;
  scrollLeft: number;
  scrollTop: number;
  width: number;
  height: number;
};

type LayoutSession = {
  main: HTMLElement;
  root: Element | null;
  items: MotionItem[];
  prevX: Float64Array;
  prevY: Float64Array;
  offX: Float64Array;
  offY: Float64Array;
  velX: Float64Array;
  velY: Float64Array;
  layoutX: Float64Array;
  layoutY: Float64Array;
  visible: Uint8Array;
  initialized: Uint8Array;
  touched: Set<HTMLElement>;
  originalTranslate: Map<HTMLElement, OriginalTranslate>;
  raf: number;
  lastTime: number;
  lastInput: number;
  lastScrollLeft: number;
  lastScrollTop: number;
  prevMainWidth: number;
  prevMainHeight: number;
};




const SPRING_OMEGA = 0.013;
const HOLD_MS = 560;
const SETTLE_EPS = 0.16;
const SETTLE_VELOCITY = 0.02;
const JUMP_X = 24;
const JUMP_Y = 9;
const FOLLOW_RESIZE_FRAME = 48;

const SKIP_TAGS = new Set([
  "SCRIPT",
  "STYLE",
  "LINK",
  "META",
  "NOSCRIPT",
  "BR",
  "WBR",
  "TEMPLATE",
  "OPTION",
  "OPTGROUP",
  "SOURCE",
  "TRACK",
  "CANVAS",
  "VIDEO",
  "AUDIO",
]);

let session: LayoutSession | null = null;
let baseline: LayoutBaseline | null = null;
let refreshTimer: number | null = null;

function scheduleBaselineRefresh(delay = 180) {
  if (typeof window === "undefined") return;
  if (refreshTimer !== null) window.clearTimeout(refreshTimer);
  refreshTimer = window.setTimeout(() => {
    refreshTimer = null;
    if (session) {
      scheduleBaselineRefresh(120);
      return;
    }
    refreshBaseline();
  }, delay);
}

function hasRunningFiniteAnimations(main: HTMLElement): boolean {
  if (typeof main.getAnimations !== "function") return false;
  for (const animation of main.getAnimations({ subtree: true })) {
    if (animation.playState !== "running") continue;
    const timing = animation.effect?.getComputedTiming();
    const endTime = timing?.endTime;
    if (typeof endTime === "number" && Number.isFinite(endTime)) return true;
  }
  return false;
}

function splitTranslate(value: string): [string, string, string] {
  const trimmed = value.trim();
  if (!trimmed || trimmed === "none") return ["0px", "0px", ""];
  const tokens: string[] = [];
  let depth = 0;
  let start = -1;
  for (let index = 0; index < trimmed.length; index += 1) {
    const char = trimmed[index];
    if (char === "(") depth += 1;
    else if (char === ")") depth = Math.max(0, depth - 1);
    if (/\s/.test(char) && depth === 0) {
      if (start >= 0) {
        tokens.push(trimmed.slice(start, index));
        start = -1;
      }
    } else if (start < 0) {
      start = index;
    }
  }
  if (start >= 0) tokens.push(trimmed.slice(start));
  return [
    tokens[0] ?? "0px",
    tokens[1] ?? "0px",
    tokens.slice(2).join(" "),
  ];
}

function refreshBaseline() {
  if (typeof document === "undefined") {
    baseline = null;
    return;
  }
  const main = document.querySelector<HTMLElement>("main");
  if (!main || !main.isConnected) {
    baseline = null;
    return;
  }


  if (hasRunningFiniteAnimations(main)) {
    scheduleBaselineRefresh(140);
    return;
  }
  const boxes = new Map<HTMLElement, BaselineBox>();
  for (const item of collectItems(main)) {
    boxes.set(item.el, { x: item.x, y: item.y });
  }
  const mainRect = main.getBoundingClientRect();
  baseline = {
    main,
    root: main.querySelector(".md3-page"),
    boxes,
    scrollLeft: main.scrollLeft,
    scrollTop: main.scrollTop,
    width: mainRect.width,
    height: mainRect.height,
  };
}

function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof document === "undefined") {
    return true;
  }
  if (document.documentElement.classList.contains("reduce-motion")) return true;
  return Boolean(
    window.matchMedia?.("(prefers-reduced-motion: reduce)").matches,
  );
}

function clearTouched(target: LayoutSession) {
  for (const el of target.touched) {
    const original = target.originalTranslate.get(el);
    if (original && original.value) {
      el.style.setProperty("translate", original.value, original.priority);
    } else {
      el.style.removeProperty("translate");
    }
  }
  target.touched.clear();
}

function stopSession(scheduleRefresh: boolean) {
  if (!session) return;
  const active = session;
  session = null;
  cancelAnimationFrame(active.raf);
  clearTouched(active);
  active.main.classList.remove("md3-layout-moving");



  if (scheduleRefresh) refreshBaseline();
}

export function cancelLayoutGlide() {
  stopSession(true);
}

function collectItems(main: HTMLElement): MotionItem[] {
  const mainRect = main.getBoundingClientRect();
  const topLimit = mainRect.top - 140;
  const bottomLimit = mainRect.bottom + 140;
  const items: MotionItem[] = [];
  const indexByNode = new Map<HTMLElement, number>();
  const roots = main.querySelectorAll<HTMLElement>("*");



  const excludedRoots: HTMLElement[] = [];

  for (const el of roots) {
    if (
      excludedRoots.length > 0 &&
      excludedRoots.some((root) => root.contains(el))
    ) {
      continue;
    }
    if (el instanceof SVGElement) continue;
    if (SKIP_TAGS.has(el.tagName)) continue;




    if (el.offsetParent === null) continue;
    const style = getComputedStyle(el);
    if (style.display === "inline" || style.display === "contents") continue;
    if (style.visibility === "hidden") continue;
    if (style.position === "fixed" || style.position === "sticky") {
      excludedRoots.push(el);
      continue;
    }
    if (
      style.animationIterationCount
        .split(",")
        .some((value) => value.trim() === "infinite")
    ) {
      excludedRoots.push(el);
      continue;
    }
    const rect = el.getBoundingClientRect();
    if (rect.width < 0.5 || rect.height < 0.5) continue;
    if (rect.bottom < topLimit || rect.top > bottomLimit) continue;
    indexByNode.set(el, items.length);
    items.push({ el, parent: -1, x: rect.left, y: rect.top });
  }

  for (const item of items) {
    let node = item.el.parentElement;
    while (node && node !== main) {
      const found = indexByNode.get(node);
      if (found !== undefined) {
        item.parent = found;
        break;
      }
      node = node.parentElement;
    }
  }

  return items;
}

function createSession(
  main: HTMLElement,
  source: LayoutBaseline | null,
): LayoutSession | null {
  const items = collectItems(main);
  if (items.length === 0) return null;
  const count = items.length;
  const prevX = new Float64Array(count);
  const prevY = new Float64Array(count);
  const layoutX = new Float64Array(count);
  const layoutY = new Float64Array(count);
  const offX = new Float64Array(count);
  const offY = new Float64Array(count);
  const velX = new Float64Array(count);
  const velY = new Float64Array(count);
  const visible = new Uint8Array(count);
  const initialized = new Uint8Array(count);
  const root = main.querySelector(".md3-page");
  const old =
    source && source.main === main && source.root === root ? source : null;
  const shiftX = old ? old.scrollLeft - main.scrollLeft : 0;
  const shiftY = old ? old.scrollTop - main.scrollTop : 0;




  for (let i = 0; i < count; i += 1) {
    const item = items[i];
    visible[i] = 1;
    const before = old?.boxes.get(item.el);
    if (before) {
      prevX[i] = before.x + shiftX;
      prevY[i] = before.y + shiftY;
      initialized[i] = 1;
    } else {
      prevX[i] = item.x;
      prevY[i] = item.y;
      initialized[i] = old ? 0 : 1;
    }
  }

  const now = performance.now();
  const mainRect = main.getBoundingClientRect();
  const active: LayoutSession = {
    main,
    root,
    items,
    prevX,
    prevY,
    offX,
    offY,
    velX,
    velY,
    layoutX,
    layoutY,
    visible,
    initialized,
    touched: new Set(),
    originalTranslate: new Map(),
    raf: 0,
    lastTime: now,
    lastInput: now,
    lastScrollLeft: main.scrollLeft,
    lastScrollTop: main.scrollTop,
    prevMainWidth: old ? old.width : mainRect.width,
    prevMainHeight: old ? old.height : mainRect.height,
  };
  main.classList.add("md3-layout-moving");
  return active;
}

function tick(now: number, advance = true) {
  const active = session;
  if (!active) return;
  if (!active.main.isConnected) {
    cancelLayoutGlide();
    return;
  }

  const {
    main,
    items,
    prevX,
    prevY,
    offX,
    offY,
    velX,
    velY,
    layoutX,
    layoutY,
  } = active;
  const count = items.length;
  const dt = Math.min(48, Math.max(4, now - active.lastTime || 16));
  if (advance) active.lastTime = now;
  const omega = SPRING_OMEGA;



  const jumpScale = Math.max(1, dt / 16.67);
  const jumpX = JUMP_X * jumpScale;
  const jumpY = JUMP_Y * jumpScale;
  const decay = Math.exp(-omega * dt);

  const scrollDeltaX = main.scrollLeft - active.lastScrollLeft;
  const scrollDeltaY = main.scrollTop - active.lastScrollTop;
  active.lastScrollLeft = main.scrollLeft;
  active.lastScrollTop = main.scrollTop;

  const mainRect = main.getBoundingClientRect();
  const mainWidthDelta = Math.abs(mainRect.width - active.prevMainWidth);
  const mainHeightDelta = Math.abs(mainRect.height - active.prevMainHeight);
  active.prevMainWidth = mainRect.width;
  active.prevMainHeight = mainRect.height;
  const resizing = mainWidthDelta > 0.5 || mainHeightDelta > 0.5;


  clearTouched(active);

  let anyConnected = false;
  for (let i = 0; i < count; i += 1) {
    const el = items[i].el;
    if (!el.isConnected) {
      active.visible[i] = 0;
      active.initialized[i] = 0;
      offX[i] = 0;
      offY[i] = 0;
      velX[i] = 0;
      velY[i] = 0;
      continue;
    }
    const rect = el.getBoundingClientRect();
    active.visible[i] = rect.width > 0 && rect.height > 0 ? 1 : 0;
    layoutX[i] = rect.left;
    layoutY[i] = rect.top;
    if (active.visible[i]) anyConnected = true;
  }

  if (!anyConnected) {
    cancelLayoutGlide();
    return;
  }

  let maxResidual = 0;
  let maxVelocity = 0;
  for (let i = 0; i < count; i += 1) {
    if (!active.visible[i]) {
      active.initialized[i] = 0;
      offX[i] = 0;
      offY[i] = 0;
      velX[i] = 0;
      velY[i] = 0;
      continue;
    }
    if (!active.initialized[i]) {
      active.initialized[i] = 1;
      prevX[i] = layoutX[i];
      prevY[i] = layoutY[i];
      offX[i] = 0;
      offY[i] = 0;
      velX[i] = 0;
      velY[i] = 0;
      continue;
    }

    const rawDx = layoutX[i] - prevX[i];
    const rawDy = layoutY[i] - prevY[i];


    const dx = rawDx + scrollDeltaX;
    const dy = rawDy + scrollDeltaY;

    let ox = offX[i];
    let oy = offY[i];



    const followsResize =
      resizing &&
      mainWidthDelta <= FOLLOW_RESIZE_FRAME &&
      mainHeightDelta <= FOLLOW_RESIZE_FRAME &&
      Math.abs(dx) <= mainWidthDelta * 1.2 + 3 &&
      Math.abs(dy) <= mainHeightDelta * 1.2 + 3;
    if (
      !followsResize &&
      (Math.abs(dy) > jumpY || Math.abs(dx) > jumpX)
    ) {
      ox -= dx;
      oy -= dy;
    }
    if (advance) {

      let vx = velX[i];
      let vy = velY[i];
      const bx = vx + omega * ox;
      const by = vy + omega * oy;
      const nextX = (ox + bx * dt) * decay;
      const nextY = (oy + by * dt) * decay;
      const nextVx = (vx - omega * bx * dt) * decay;
      const nextVy = (vy - omega * by * dt) * decay;
      ox = nextX;
      oy = nextY;
      vx = nextVx;
      vy = nextVy;
      if (Math.abs(ox) < 0.02 && Math.abs(vx) < 0.01) {
        ox = 0;
        vx = 0;
      }
      if (Math.abs(oy) < 0.02 && Math.abs(vy) < 0.01) {
        oy = 0;
        vy = 0;
      }
      offX[i] = ox;
      offY[i] = oy;
      velX[i] = vx;
      velY[i] = vy;

      const residual = Math.abs(ox) > Math.abs(oy) ? Math.abs(ox) : Math.abs(oy);
      if (residual > maxResidual) maxResidual = residual;
      const velocity = Math.abs(vx) > Math.abs(vy) ? Math.abs(vx) : Math.abs(vy);
      if (velocity > maxVelocity) maxVelocity = velocity;
    } else {


      offX[i] = ox;
      offY[i] = oy;
    }
    prevX[i] = layoutX[i];
    prevY[i] = layoutY[i];
  }


  for (let i = 0; i < count; i += 1) {
    if (!active.visible[i]) continue;
    const parent = items[i].parent;
    const parentX = parent >= 0 ? offX[parent] : 0;
    const parentY = parent >= 0 ? offY[parent] : 0;
    const ownX = offX[i] - parentX;
    const ownY = offY[i] - parentY;
    if (Math.abs(ownX) < 0.05 && Math.abs(ownY) < 0.05) continue;
    const el = items[i].el;


    if (!active.originalTranslate.has(el)) {
      active.originalTranslate.set(el, {
        value: el.style.getPropertyValue("translate"),
        priority: el.style.getPropertyPriority("translate"),
      });
    }
    const base = splitTranslate(getComputedStyle(el).translate);
    const composed =
      `calc(${base[0]} + ${ownX.toFixed(3)}px) calc(${base[1]} + ${ownY.toFixed(3)}px)` +
      (base[2] ? ` ${base[2]}` : "");
    el.style.setProperty("translate", composed, "important");
    active.touched.add(el);
  }

  if (!advance) return;
  if (
    maxResidual < SETTLE_EPS &&
    maxVelocity < SETTLE_VELOCITY &&
    now - active.lastInput > HOLD_MS
  ) {
    cancelLayoutGlide();
    return;
  }
  active.raf = requestAnimationFrame(tick);
}

function startGlide(useBaseline: boolean) {
  if (typeof window === "undefined" || typeof document === "undefined") return;
  if (prefersReducedMotion()) {
    stopSession(false);
    return;
  }
  const main = document.querySelector<HTMLElement>("main");
  if (!main) return;
  const now = performance.now();
  if (session) {
    if (
      session.main === main &&
      session.root === main.querySelector(".md3-page")
    ) {
      session.lastInput = now;
      if (useBaseline) tick(now, false);
      return;
    }
    stopSession(false);
  }
  const created = createSession(main, useBaseline ? baseline : null);
  session = created;
  if (!created) return;
  if (useBaseline) {




    tick(now, false);
    if (session === created) created.raf = requestAnimationFrame(tick);
  } else {
    created.raf = requestAnimationFrame(tick);
  }
}






export function beginLayoutGlide() {
  startGlide(false);
}






export function initLayoutMotion(): () => void {
  if (typeof window === "undefined" || typeof document === "undefined") {
    return () => {};
  }
  const main = document.querySelector<HTMLElement>("main");

  const onResize = () => {
    startGlide(true);
    scheduleBaselineRefresh(200);
  };
  window.addEventListener("resize", onResize);

  const onLayoutChange = () => scheduleBaselineRefresh();
  const onScroll = () => scheduleBaselineRefresh();
  main?.addEventListener("scroll", onScroll, { passive: true });
  let resizeObserver: ResizeObserver | null = null;
  if (main && typeof ResizeObserver !== "undefined") {
    resizeObserver = new ResizeObserver(onLayoutChange);
    resizeObserver.observe(main);
  }
  let mutationObserver: MutationObserver | null = null;
  if (main && typeof MutationObserver !== "undefined") {
    mutationObserver = new MutationObserver(onLayoutChange);
    mutationObserver.observe(main, {
      childList: true,
      subtree: true,
      characterData: true,
    });
  }
  const onResourceLoad = () => scheduleBaselineRefresh();
  main?.addEventListener("load", onResourceLoad, true);
  const onAnimationEnd = (event: Event) => {
    const target = event.target;
    if (target instanceof Node && main?.contains(target)) {
      scheduleBaselineRefresh(40);
    }
  };
  document.addEventListener("transitionend", onAnimationEnd, true);
  document.addEventListener("animationend", onAnimationEnd, true);

  refreshBaseline();
  scheduleBaselineRefresh(80);

  let disposed = false;
  return () => {
    if (disposed) return;
    disposed = true;
    window.removeEventListener("resize", onResize);
    main?.removeEventListener("scroll", onScroll);
    resizeObserver?.disconnect();
    mutationObserver?.disconnect();
    main?.removeEventListener("load", onResourceLoad, true);
    document.removeEventListener("transitionend", onAnimationEnd, true);
    document.removeEventListener("animationend", onAnimationEnd, true);
    if (refreshTimer !== null) {
      window.clearTimeout(refreshTimer);
      refreshTimer = null;
    }
    stopSession(false);
    baseline = null;
  };
}
