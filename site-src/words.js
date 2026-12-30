// The text of the page: what it does while it is scrolled, and the line that types itself.
import gsap from "gsap";

/// One paused timeline over the whole page. Its time is the scroll in screens.
export function createWords(size, isStill) {
  if (isStill) return { time() {}, kill() {} };
  const { vh, vw } = size, work = size.work / vh, room = size.eyes / vh, get = size.get / vh, end = size.end / vh;
  const tl = gsap.timeline({ paused: true, defaults: { ease: "none" } });
  // In a low window the first part is higher than the window, and its words come into view later.
  tl.to(".pitch", { y: -vh * 0.05, opacity: 0, duration: 0.24 }, Math.max(0, work - 1) + 0.03);
  const lines = [[0.0, 0.4], [0.46, 1.04], [1.2, 1.68]];
  document.querySelectorAll(".says span").forEach((line, i) => {
    const [on, off] = lines[i];
    tl.fromTo(line, { yPercent: 115 }, { yPercent: 0, duration: 0.16, ease: "power3.out" }, work + on);
    tl.to(line, { yPercent: -115, duration: 0.12, ease: "power2.in" }, work + off - 0.08);
  });
  tl.fromTo(".says i", { opacity: 0 }, { opacity: 1, duration: 0.2 }, work - 0.06).to(".says i", { opacity: 0, duration: 0.2 }, work + 1.5);
  // Dark words need the light, white ones the night.
  tl.fromTo(".moods h2", { opacity: 0 }, { opacity: 1, duration: 0.14 }, room - 0.36).to(".moods", { opacity: 0, duration: 0.16 }, room + 0.1);
  tl.fromTo(".words button", { x: vw * 0.12, opacity: 0 }, { x: 0, opacity: 1, duration: 0.24, stagger: 0.03, ease: "power3.out" }, room - 0.38);
  tl.fromTo(".ask .line > span", { yPercent: 115 }, { yPercent: 0, duration: 0.26, ease: "power3.out" }, get - 0.38);
  tl.fromTo(".ask .go, .ask p", { opacity: 0, scale: 0.8 }, { opacity: 1, scale: 1, duration: 0.16, stagger: 0.03, ease: "back.out(1.5)" }, get - 0.32);
  tl.fromTo(".facts li", { opacity: 0, y: 40 }, { opacity: 1, y: 0, duration: 0.16, stagger: 0.022, ease: "power2.out" }, end - 0.32);
  tl.set({}, {}, end);
  return tl;
}

export function type(out, isWatched, look) {
  const lines = ["Play lo-fi on YouTube", "Reply to Ann in Messages", "Make it dark", "Find my flight in Mail"];
  let turn = 0;
  const next = () => {
    const text = lines[turn++ % lines.length], s = { n: out.textContent.length };
    const write = () => {
      const count = Math.round(s.n);
      if (out.textContent.length !== count) out.textContent = text.slice(0, count);
      if (isWatched()) look(-0.6 + count * 0.035, 0.95);
    };
    gsap.timeline({ onComplete: next })
      .to(s, { n: text.length, duration: (text.length - s.n) * 0.055, ease: "none", onUpdate: write })
      .to(s, { n: 0, duration: 0.4, ease: "none", delay: 1.9, onUpdate: write });
  };
  next();
}
