/**
 * Smooths abrupt layout shifts inside the main content area.
 *
 * Sidebar collapse, interface-scale changes and window resizing reflow
 * wrapping rows and centered sections. Those reflows are discrete: a button
 * can jump from one flex line (or one column) to another in a single frame.
 *
 * This controller samples element boxes while a layout transition is active.
 * Continuous movement is followed immediately (so nothing trails behind the
 * sidebar), while a sudden displacement is absorbed into an offset that eases
 * back to zero. Offsets are stored in absolute viewport coordinates and only
 * the difference from a tracked ancestor is written, which keeps descendants
 * moving together without double transforms.
 */

type MotionItem = {
  el: HTMLElement;
  parent: number;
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
  raf: number;
  lastTime: number;
  lastInput: number;
  lastScrollLeft: number;
  lastScrollTop: number;
  prevMainWidth: number;
  prevMainHeight: number;
};

// Critically damped spring frequency (1/ms). Settles in roughly 0.4s with a
// gentle start and a soft landing, unlike an exponential that kicks off at
// full speed on its very first frame.
const SPRING_OMEGA = 0.017;
const HOLD_MS = 560;
const SETTLE_EPS = 0.16;
const SETTLE_VELOCITY = 0.02; // px/ms
const JUMP_X = 24;
const JUMP_Y = 9;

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
    el.style.removeProperty("translate");
  }
  target.touched.clear();
}

export function cancelLayoutGlide() {
  if (!session) return;
  const active = session;
  session = null;
  cancelAnimationFrame(active.raf);
  clearTouched(active);
  active.main.classList.remove("md3-layout-moving");
}

function collectItems(main: HTMLElement): MotionItem[] {
  const mainRect = main.getBoundingClientRect();
  const topLimit = mainRect.top - 140;
  const bottomLimit = mainRect.bottom + 140;
  const items: MotionItem[] = [];
  const indexByNode = new Map<HTMLElement, number>();
  const roots = main.querySelectorAll<HTMLElement>("*");

  for (const el of roots) {
    if (el instanceof SVGElement) continue;
    if (SKIP_TAGS.has(el.tagName)) continue;
    const style = getComputedStyle(el);
    if (style.display === "inline" || style.display === "contents") continue;
    if (style.visibility === "hidden" || style.position === "fixed") continue;
    const rect = el.getBoundingClientRect();
    if (rect.width < 0.5 || rect.height < 0.5) continue;
    if (rect.bottom < topLimit || rect.top > bottomLimit) continue;
    indexByNode.set(el, items.length);
    items.push({ el, parent: -1 });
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

function createSession(main: HTMLElement): LayoutSession | null {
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

  // Capture the pre-change boxes before any transition progresses.
  for (let i = 0; i < count; i += 1) {
    const rect = items[i].el.getBoundingClientRect();
    prevX[i] = rect.left;
    prevY[i] = rect.top;
    visible[i] = rect.width > 0 && rect.height > 0 ? 1 : 0;
    initialized[i] = 1;
  }

  const now = performance.now();
  const mainRect = main.getBoundingClientRect();
  const active: LayoutSession = {
    main,
    root: main.querySelector(".md3-page"),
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
    raf: 0,
    lastTime: now,
    lastInput: now,
    lastScrollLeft: main.scrollLeft,
    lastScrollTop: main.scrollTop,
    prevMainWidth: mainRect.width,
    prevMainHeight: mainRect.height,
  };
  main.classList.add("md3-layout-moving");
  active.raf = requestAnimationFrame(tick);
  return active;
}

function tick(now: number) {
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
  active.lastTime = now;
  const omega = SPRING_OMEGA;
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

  // Strip our translates so every measurement is a true layout box.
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
    // Scroll moves boxes in the viewport on its own; do not treat that as a
    // layout jump or scrolling would lag behind the wheel.
    const dx = rawDx + scrollDeltaX;
    const dy = rawDy + scrollDeltaY;

    let ox = offX[i];
    let oy = offY[i];
    // Movement proportional to the window/container size changing is a
    // continuous resize, not a reflow jump, even when the drag is fast.
    const followsResize =
      resizing &&
      Math.abs(dx) <= mainWidthDelta * 1.2 + 3 &&
      Math.abs(dy) <= mainHeightDelta * 1.2 + 3;
    if (
      !followsResize &&
      (Math.abs(dy) > JUMP_Y || Math.abs(dx) > JUMP_X)
    ) {
      ox -= dx;
      oy -= dy;
    }
    // Exact critically damped spring step towards zero offset.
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
    prevX[i] = layoutX[i];
    prevY[i] = layoutY[i];

    const residual = Math.abs(ox) > Math.abs(oy) ? Math.abs(ox) : Math.abs(oy);
    if (residual > maxResidual) maxResidual = residual;
    const velocity = Math.abs(vx) > Math.abs(vy) ? Math.abs(vx) : Math.abs(vy);
    if (velocity > maxVelocity) maxVelocity = velocity;
  }

  // Write only the offset that differs from the nearest tracked ancestor.
  for (let i = 0; i < count; i += 1) {
    if (!active.visible[i]) continue;
    const parent = items[i].parent;
    const parentX = parent >= 0 ? offX[parent] : 0;
    const parentY = parent >= 0 ? offY[parent] : 0;
    const ownX = offX[i] - parentX;
    const ownY = offY[i] - parentY;
    if (Math.abs(ownX) < 0.05 && Math.abs(ownY) < 0.05) continue;
    const el = items[i].el;
    // Preserve any existing translate (for example a switch thumb or a
    // centered icon) by composing our offset on top of it.
    let baseX = "0px";
    let baseY = "0px";
    const base = getComputedStyle(el).translate;
    if (base && base !== "none") {
      const parts = base.split(/\s+/);
      if (parts[0]) baseX = parts[0];
      if (parts[1]) baseY = parts[1];
    }
    el.style.setProperty(
      "translate",
      `calc(${baseX} + ${ownX.toFixed(3)}px) calc(${baseY} + ${ownY.toFixed(3)}px)`,
      "important",
    );
    active.touched.add(el);
  }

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

/**
 * Call right before a state change that can reflow the main area, or on every
 * resize event. Repeated calls keep the active follow loop alive.
 */
export function beginLayoutGlide() {
  if (typeof window === "undefined" || typeof document === "undefined") return;
  if (prefersReducedMotion()) {
    cancelLayoutGlide();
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
      return;
    }
    cancelLayoutGlide();
  }
  session = createSession(main);
}
