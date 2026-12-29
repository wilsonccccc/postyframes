const show = (s) => Math.floor(s / 60) + ":" + String(Math.floor(s % 60)).padStart(2, "0");
const engines = new Map();
const engineAt = (url) => {
  if (!engines.has(url)) {
    const got = fetch(url).then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(url + " is missing")))).then((b) => WebAssembly.compile(b));
    got.catch(() => engines.delete(url));
    engines.set(url, got);
  }
  return engines.get(url);
};

const host = (memory) => {
  let box = null, make = null, last = new Uint8Array(0), said = "";
  const text = (p, n) => new TextDecoder().decode(new Uint8Array(memory().buffer, p, n));
  const give = (v, bad) => { last = new TextEncoder().encode(String(v)); return bad ? -last.length - 1 : last.length; };
  const run = (code) => {
    let err = null;
    box.onerror = (m) => { err = String(m).replace(/^Uncaught /, ""); return true; };
    const s = make("script");
    s.textContent = code;
    box.document.head.appendChild(s);
    s.remove();
    return err;
  };
  let frame = null;
  return { pf: {
    js_start: (p, n) => { if (frame) frame.remove(); frame = document.createElement("iframe"); frame.style.display = "none"; document.body.appendChild(frame); box = frame.contentWindow; make = box.document.createElement.bind(box.document); box.emit = (v) => { said += String(v); }; return run(text(p, n)) ? -1 : 0; },
    js_eval: (p, n) => { said = ""; const err = run(text(p, n)); return err ? give(err, true) : give(said); },
    js_has: (p, n) => (typeof box[text(p, n)] === "function" ? 1 : 0),
    js_call: (p, n, t, k) => { try { const v = box[text(p, n)](t, k); if (v == null) return 0; return typeof v === "string" ? give(v) : give("must return the shapes as a string", true); } catch (e) { return give((e && e.message) || e, true); } },
    js_read: (p) => { new Uint8Array(memory().buffer, p, last.length).set(last); },
  } };
};

export class Engine {
  static async open({ engine, film, files = {}, facts = null }) {
    let x = null;
    const module = engine instanceof WebAssembly.Module ? engine : await WebAssembly.compile(engine);
    x = (await WebAssembly.instantiate(module, host(() => x.memory))).exports;
    const e = new Engine();
    e.x = x;
    for (const [name, data] of Object.entries(files)) e.give([new TextEncoder().encode(name), new Uint8Array(data)], (...a) => x.pf_file(...a));
    if (facts) e.give([new Uint8Array(facts)], (...a) => x.pf_facts(...a));
    e.tell("pf_load", film);
    return e;
  }

  give(all, then) {
    const at = all.map((bytes) => {
      const p = this.x.pf_alloc(bytes.length);
      new Uint8Array(this.x.memory.buffer, p, bytes.length).set(bytes);
      return p;
    });
    const out = then(...all.flatMap((b, i) => [at[i], b.length]));
    all.forEach((b, i) => this.x.pf_free(at[i], b.length));
    return out;
  }

  tell(name, text) {
    const good = this.give([new TextEncoder().encode(text)], (...a) => this.x[name](...a));
    const said = new TextDecoder().decode(new Uint8Array(this.x.memory.buffer, this.x.pf_text(), this.x.pf_text_len()));
    if (!good) throw new Error(said);
    this.about = JSON.parse(said);
    return this.about;
  }

  load(film) { return this.tell("pf_load", film); }

  change(values) { return this.tell("pf_change", JSON.stringify(values)); }

  frame(t) {
    const { width, height } = this.about, p = this.x.pf_frame(t);
    return new Uint8ClampedArray(this.x.memory.buffer, p, width * height * 4);
  }
}

const LOOK = `
  :host { display: block; position: relative; overflow: hidden; container-type: inline-size; font: 13px/1 system-ui, -apple-system, "Segoe UI", sans-serif; }
  :host([hidden]) { display: none; }
  canvas { display: block; width: 100%; height: 100%; object-fit: contain; background: center / contain no-repeat; }
  :host([controls]) canvas { cursor: pointer; }
  .note { position: absolute; inset: auto 12px 56px 12px; color: #fff; font-size: 13px; line-height: 1.4; text-shadow: 0 1px 3px #000; white-space: pre-wrap; }
  .bar { position: absolute; left: 0; right: 0; bottom: 0; display: none; align-items: center; gap: 10px; padding: 28px 12px 10px; color: #fff; background: linear-gradient(transparent, rgba(0, 0, 0, 0.62)); opacity: 0; transition: opacity 0.2s; }
  :host([controls]) .bar { display: flex; }
  :host(:hover) .bar, :host(:focus-within) .bar, .bar.paused { opacity: 1; }
  button { all: unset; display: grid; place-items: center; width: 34px; height: 34px; border-radius: 50%; cursor: pointer; }
  button:hover { background: rgba(255, 255, 255, 0.16); }
  button:focus-visible { outline: 2px solid #fff; outline-offset: 1px; }
  button[aria-pressed="false"] { opacity: 0.5; }
  button[hidden] { display: none; }
  svg { width: 18px; height: 18px; fill: currentColor; }
  input { flex: 1; min-width: 40px; height: 4px; margin: 0; appearance: none; -webkit-appearance: none; border-radius: 2px; cursor: pointer; background: linear-gradient(to right, #fff var(--at, 0%), rgba(255, 255, 255, 0.3) var(--at, 0%)); }
  input::-webkit-slider-thumb { -webkit-appearance: none; width: 12px; height: 12px; border-radius: 50%; background: #fff; }
  input::-moz-range-thumb { width: 12px; height: 12px; border: 0; border-radius: 50%; background: #fff; }
  time { font-variant-numeric: tabular-nums; min-width: 74px; text-align: right; }
  @container (max-width: 340px) { #loop, time { display: none; } .bar { gap: 4px; padding: 24px 6px 6px; } }
  @media (prefers-reduced-motion: reduce) { .bar { transition: none; } }
`;

const BODY = `
  <canvas id="c" role="img"></canvas>
  <div class="note" id="note" role="status"></div>
  <div class="bar paused" id="bar">
    <button id="play" aria-label="Play"><svg viewBox="0 0 24 24"><path id="icon" d="M8 5v14l11-7z"/></svg></button>
    <input id="seek" type="range" min="0" max="1000" value="0" aria-label="Position">
    <time id="clock">0:00 / 0:00</time>
    <button id="loop" aria-label="Repeat"><svg viewBox="0 0 24 24"><path d="M7 7h10v3l4-4-4-4v3H5v6h2zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2z"/></svg></button>
    <button id="sound" aria-label="Sound" hidden><svg viewBox="0 0 24 24"><path d="M3 9v6h4l5 5V4L7 9zm13.5 3A4.5 4.5 0 0 0 14 8v8a4.5 4.5 0 0 0 2.5-4z"/></svg></button>
    <button id="full" aria-label="Full screen"><svg viewBox="0 0 24 24"><path d="M7 14H5v5h5v-2H7zm-2-4h2V7h3V5H5zm12 7h-3v2h5v-5h-2zM14 5v2h3v3h2V5z"/></svg></button>
  </div>
`;

class Player extends (globalThis.HTMLElement || Object) {
  static observedAttributes = ["src", "loop", "muted", "values"];

  #at = 0;
  #paused = true;
  #ended = false;
  #drawn = -1;
  #last = 0;
  #told = 0;
  #volume = 1;
  #muted = false;
  #info = null;
  #tune = null;
  #engine = null;
  #opening = null;
  #ready = null;
  #run = 0;
  #wanted = {};
  #q;

  constructor() {
    super();
    const root = this.attachShadow({ mode: "open" });
    root.innerHTML = `<style>${LOOK}</style>${BODY}`;
    this.#q = (id) => root.getElementById(id);
    const q = this.#q;
    q("c").addEventListener("click", () => this.controls && this.#toggle());
    q("play").addEventListener("click", () => this.#toggle());
    q("seek").addEventListener("input", () => { this.currentTime = (q("seek").value / 1000) * this.duration; });
    q("loop").addEventListener("click", () => { this.loop = !this.loop; });
    q("sound").addEventListener("click", () => { this.muted = !this.muted; });
    q("full").addEventListener("click", () => (document.fullscreenElement ? document.exitFullscreen() : this.requestFullscreen && this.requestFullscreen()));
    this.addEventListener("keydown", (e) => {
      if (!this.controls) return;
      const on = e.composedPath()[0];
      if (e.key === " " && on.tagName !== "BUTTON") { e.preventDefault(); this.#toggle(); }
      if (on.tagName === "INPUT") return;
      if (e.key === "ArrowRight") this.currentTime = this.#at + 1;
      if (e.key === "ArrowLeft") this.currentTime = this.#at - 1;
    });
  }

  connectedCallback() {
    if (!this.hasAttribute("tabindex") && this.controls) this.tabIndex = 0;
    if (this.src && !this.#ready) this.#start();
  }

  disconnectedCallback() { this.pause(); }

  attributeChangedCallback(name, old, now) {
    if (name === "src" && old !== now && this.isConnected) this.#start();
    if (name === "loop") this.#q("loop").setAttribute("aria-pressed", this.loop);
    if (name === "muted" && now !== null) this.muted = true;
    if (name === "values" && old !== now && this.#ready) this.#asked().then((v) => this.set(v)).catch((e) => this.#fail(e));
  }

  get src() { return this.getAttribute("src"); }
  set src(v) { this.setAttribute("src", v); }
  get controls() { return this.hasAttribute("controls"); }
  set controls(v) { this.toggleAttribute("controls", !!v); }
  get loop() { return this.hasAttribute("loop"); }
  set loop(v) { this.toggleAttribute("loop", !!v); }
  get paused() { return this.#paused; }
  get ended() { return this.#ended; }
  get duration() { return this.#info ? this.#info.duration : NaN; }
  get videoWidth() { return this.#info ? this.#info.width : 0; }
  get videoHeight() { return this.#info ? this.#info.height : 0; }
  get values() { return { ...(this.#info ? this.#info.values : {}) }; }
  get ready() { return this.#ready || Promise.reject(new Error("the player has no src yet")); }
  get muted() { return this.#muted; }
  set muted(v) {
    this.#muted = !!v;
    if (this.#tune) this.#tune.muted = this.#muted;
    this.#q("sound").setAttribute("aria-pressed", !this.#muted);
  }
  get volume() { return this.#volume; }
  set volume(v) { this.#volume = Math.max(0, Math.min(1, +v)); if (this.#tune) this.#tune.volume = this.#volume; }
  get currentTime() { return this.#at; }
  set currentTime(t) {
    const go = () => {
      this.#at = Math.max(0, Math.min(this.duration - 1 / this.#info.fps, +t || 0));
      this.#ended = false;
      if (this.#tune) this.#tune.currentTime = this.#at;
      this.#paint();
      return this.#open().then(() => { this.#draw(); this.#say("seeked"); this.#say("timeupdate"); });
    };
    (this.#info ? go() : this.ready.then(go)).catch(() => {});
  }

  async play() {
    await this.ready;
    await this.#open();
    if (!this.#paused) return;
    if (this.#at >= this.duration - 1.5 / this.#info.fps) this.#at = 0;
    this.#paused = this.#ended = false;
    if (this.#tune) {
      this.#tune.currentTime = this.#at;
      await this.#tune.play().catch(() => { this.muted = true; return this.#tune.play().catch(() => {}); });
    }
    if (this.#paused) return;
    this.#last = performance.now();
    this.#state();
    this.#say("play");
    cancelAnimationFrame(this.#run);
    this.#run = requestAnimationFrame((now) => this.#tick(now));
  }

  pause() {
    if (this.#paused) return;
    this.#paused = true;
    if (this.#tune) this.#tune.pause();
    this.#state();
    this.#say("pause");
  }

  async set(values) {
    await this.ready;
    this.#wanted = { ...this.#wanted, ...values };
    const e = await this.#open();
    await Promise.resolve();
    const now = this.#wanted;
    this.#wanted = {};
    if (Object.keys(now).length) this.#take(e.change(now));
    this.#say("change");
    return this.values;
  }

  async load(film) {
    await this.ready;
    this.#take((await this.#open()).load(film));
    this.#say("change");
    return this.values;
  }

  async picture(t = this.#at) {
    await this.ready;
    const px = (await this.#open()).frame(t);
    return new ImageData(new Uint8ClampedArray(px), this.videoWidth, this.videoHeight);
  }

  #say(name, detail) { this.dispatchEvent(new CustomEvent(name, { detail })); }

  #fail(e) {
    if (this.controls) this.#q("note").textContent = "This film can't play here: " + e.message;
    this.#say("error", e);
  }

  async #asked() {
    const text = this.getAttribute("values");
    if (!text) return {};
    try { return JSON.parse(text); } catch { throw new Error('values must be JSON, like values=\'{"name": "Ada"}\''); }
  }

  #start() {
    this.pause();
    if (this.#tune) this.#tune.pause();
    this.#engine = this.#opening = this.#tune = this.#info = null;
    this.#at = 0;
    this.#drawn = -1;
    this.#wanted = {};
    this.#q("note").textContent = "";
    const home = new URL(this.src.replace(/\/?$/, "/"), document.baseURI);
    const mine = (this.#ready = (async () => {
      const r = await fetch(new URL("film.json", home));
      if (!r.ok) throw new Error(new URL("film.json", home) + " is missing. Give src the folder that embed --live wrote");
      const info = await r.json();
      if (this.#ready !== mine) return;
      this.#info = { ...info, home };
      this.style.aspectRatio ||= `${info.width} / ${info.height}`;
      const c = this.#q("c");
      c.setAttribute("aria-label", this.getAttribute("title") || info.title);
      const first = await this.#asked();
      if (Object.keys(first).length) await this.#open().then((e) => this.#take(e.change(first)));
      else c.style.backgroundImage = `url("${new URL(info.poster, home)}")`;
      if (info.sound) {
        this.#tune = new Audio(new URL("sound.m4a", home));
        this.#tune.muted = this.#muted;
        this.#tune.volume = this.#volume;
      }
      this.#q("sound").hidden = !info.sound;
      this.#paint();
      this.#say("loadedmetadata");
      if (this.hasAttribute("autoplay")) { this.muted = true; setTimeout(() => this.play().catch(() => {})); }
    })());
    mine.catch((e) => this.#ready === mine && this.#fail(e));
  }

  #open() {
    if (this.#opening) return this.#opening;
    const { home, files, facts } = this.#info;
    const get = (f) => fetch(new URL(f.split("/").map(encodeURIComponent).join("/"), home)).then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(f + " is missing"))));
    const mine = (this.#opening = (async () => {
      const [engine, film, known, ...rest] = await Promise.all([engineAt(new URL("postyframes.wasm", home).href), get("film.html"), facts ? get("sound.json") : null, ...files.map(get)]);
      const e = await Engine.open({ engine, film: new TextDecoder().decode(film), files: Object.fromEntries(files.map((n, i) => [n, rest[i]])), facts: known });
      if (this.#opening !== mine) throw new Error("another film was opened");
      this.#engine = e;
      this.#take(e.about);
      return e;
    })());
    mine.catch((e) => { if (this.#opening === mine) { this.#opening = null; this.#fail(e); } });
    return mine;
  }

  #take(about) {
    Object.assign(this.#info, about);
    this.#at = Math.min(this.#at, about.duration - 1 / about.fps);
    this.#drawn = -1;
    this.#draw();
    this.#paint();
  }

  #draw() {
    if (!this.#engine) return;
    const { fps, duration, width, height } = this.#info, c = this.#q("c");
    const n = Math.min(Math.floor(this.#at * fps + 1e-6), Math.ceil(duration * fps) - 1);
    if (n === this.#drawn) return;
    if (c.width !== width || c.height !== height) { c.width = width; c.height = height; }
    c.getContext("2d").putImageData(new ImageData(this.#engine.frame(n / fps), width, height), 0, 0);
    c.style.backgroundImage = "";
    this.#drawn = n;
  }

  #paint() {
    const { duration } = this.#info, seek = this.#q("seek");
    seek.value = (this.#at / duration) * 1000;
    seek.style.setProperty("--at", seek.value / 10 + "%");
    this.#q("clock").textContent = show(this.#at) + " / " + show(duration);
  }

  #state() {
    this.#q("bar").classList.toggle("paused", this.#paused);
    this.#q("icon").setAttribute("d", this.#paused ? "M8 5v14l11-7z" : "M6 5h4v14H6zm8 0h4v14h-4z");
    this.#q("play").setAttribute("aria-label", this.#paused ? "Play" : "Pause");
  }

  #toggle() { if (this.#paused) this.play().catch(() => {}); else this.pause(); }

  #tick(now) {
    if (this.#paused) return;
    const { duration, fps, back } = this.#info, tune = this.#tune;
    const live = tune && !tune.paused && !tune.ended;
    this.#at = live ? tune.currentTime : this.#at + Math.min((now - this.#last) / 1000, 0.25);
    this.#last = now;
    if (tune) tune.loop = !!back && this.loop;
    if (this.#at >= duration) {
      if (this.loop && back && live) this.#at = duration - 1 / fps;
      else if (this.loop) { this.#at = tune ? 0 : this.#at % duration; if (tune) { tune.currentTime = 0; tune.play().catch(() => {}); } }
      else {
        this.#at = duration - 1 / fps;
        this.#draw();
        this.#paint();
        this.pause();
        this.#ended = true;
        this.#say("ended");
        return;
      }
    }
    this.#draw();
    this.#paint();
    if (now - this.#told > 240) { this.#told = now; this.#say("timeupdate"); }
    this.#run = requestAnimationFrame((n) => this.#tick(n));
  }
}

if (globalThis.customElements && !customElements.get("postyframes-film")) customElements.define("postyframes-film", Player);
export default Player;
