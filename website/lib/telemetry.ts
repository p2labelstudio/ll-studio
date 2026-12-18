// Script errors and page speed (Core Web Vitals) for the analytics in components/Analytics.tsx.
// Nothing here sends anything itself: every reading goes through `send`, the tracker's own
// queue, which already batches events and delivers what is left when the page is hidden.

type Send = (name: string, data: Record<string, unknown>) => void;

const MAX_ERRORS = 5;
/** Noise from browser extensions and the browser itself, not from our pages. */
const IGNORED = /^Script error\.?$|ResizeObserver loop|extension:\/\//i;

/** Uncaught errors and rejected promises: the message and our file's path only, a few a page. */
function watchErrors(send: Send) {
  let sent = 0;
  const report = (message: string, file?: string, line?: number) => {
    if (sent >= MAX_ERRORS || !message || IGNORED.test(message) || (file && IGNORED.test(file))) return;
    sent++;
    let source: string | undefined;
    try {
      // Only the path: no query string, which could carry anything.
      source = file ? new URL(file, location.href).pathname : undefined;
    } catch {
      source = undefined;
    }
    send("js_error", { message: message.slice(0, 200), source, line, path: location.pathname });
  };
  const onError = (e: ErrorEvent) => report(e.message, e.filename, e.lineno);
  const onRejection = (e: PromiseRejectionEvent) => {
    const r: unknown = e.reason;
    report(r instanceof Error ? `${r.name}: ${r.message}` : String(r ?? "Unhandled rejection"));
  };
  addEventListener("error", onError);
  addEventListener("unhandledrejection", onRejection);
}

type Shift = PerformanceEntry & { value: number; hadRecentInput: boolean };
type Timing = PerformanceEntry & { interactionId?: number; duration: number };

/**
 * The load's Core Web Vitals, sent once when the page is first hidden (closed, switched away
 * from or left): LCP, CLS, INP (slowest interaction), FCP and TTFB, in milliseconds (CLS as a
 * score). A page that opened in the background skips LCP and FCP, which would be meaningless.
 */
function watchVitals(send: Send) {
  const supported = typeof PerformanceObserver === "undefined" ? [] : (PerformanceObserver.supportedEntryTypes ?? []);
  const startedHidden = document.visibilityState === "hidden";
  const v: Record<string, number> = {};
  let windowValue = 0;
  let windowStart = 0;
  let windowLast = 0;
  const observers: [PerformanceObserver, (e: PerformanceEntry) => void][] = [];
  const observe = (type: string, each: (e: PerformanceEntry) => void, extra: Record<string, unknown> = {}) => {
    if (!supported.includes(type)) return;
    const o = new PerformanceObserver((list) => list.getEntries().forEach(each));
    o.observe({ type, buffered: true, ...extra } as PerformanceObserverInit);
    observers.push([o, each]);
  };

  if (!startedHidden) {
    observe("largest-contentful-paint", (e) => (v.lcp = Math.round(e.startTime)));
    observe("paint", (e) => {
      if (e.name === "first-contentful-paint") v.fcp = Math.round(e.startTime);
    });
  }
  // CLS: the largest burst of shifts (gaps under 1 s, bursts under 5 s), ignoring shifts
  // right after the person's own input.
  observe("layout-shift", (entry) => {
    const e = entry as Shift;
    if (e.hadRecentInput) return;
    if (windowValue && (e.startTime - windowLast > 1000 || e.startTime - windowStart > 5000)) windowValue = 0;
    if (!windowValue) windowStart = e.startTime;
    windowValue += e.value;
    windowLast = e.startTime;
    v.cls = Math.max(v.cls ?? 0, Math.round(windowValue * 1000) / 1000);
  });
  // INP, simplified: the slowest interaction on the page.
  observe(
    "event",
    (entry) => {
      const e = entry as Timing;
      if (e.interactionId) v.inp = Math.max(v.inp ?? 0, Math.round(e.duration));
    },
    { durationThreshold: 40 },
  );
  const nav = performance.getEntriesByType("navigation")[0] as PerformanceNavigationTiming | undefined;
  if (nav && nav.responseStart > 0) v.ttfb = Math.round(nav.responseStart);

  let done = false;
  const report = () => {
    if (done || document.visibilityState !== "hidden") return;
    done = true;
    // Readings the observers have not delivered yet still count.
    for (const [o, each] of observers) o.takeRecords().forEach(each);
    if (Object.keys(v).length) send("web_vitals", { ...v, path: location.pathname });
  };
  // On the document, so this runs before the tracker's own flush, which listens on window.
  document.addEventListener("visibilitychange", report);
}

/**
 * Starts both, once for the page and for good: they must outlive a crashed component tree,
 * which is exactly when an error report matters.
 */
let watching = false;
export function watchPage(send: Send) {
  if (watching) return;
  watching = true;
  watchErrors(send);
  watchVitals(send);
}
