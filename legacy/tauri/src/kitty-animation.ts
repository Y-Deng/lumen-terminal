import { number as n, type KittyCommand } from "./kitty-protocol";

/** Protocol state, independent of rendering. Gaps belong to the outgoing frame. */
export class KittyAnimation {
  current = 0;
  visible = 0;
  gaps = [0];
  state = 1;
  loops = 0;
  limit = 1;
  private timer?: ReturnType<typeof setTimeout>;
  private due = 0;
  constructor(private changed: () => void) {}
  dispose() {
    clearTimeout(this.timer);
    this.timer = undefined;
  }
  control(c: KittyCommand) {
    const frame = n(c, "r"),
      current = n(c, "c"),
      state = n(c, "s");
    if (state > 3) throw new Error("EINVAL:invalid animation state");
    if (frame > this.gaps.length || current > this.gaps.length)
      throw new Error("ENOENT:animation frame not found");
    if (frame && n(c, "z")) this.gaps[frame - 1] = Math.max(0, n(c, "z"));
    if (current) this.current = current - 1;
    if (n(c, "v")) this.limit = n(c, "v");
    if (state) this.state = state;
    if (this.state === 1) this.loops = 0;
    if (this.state === 1 && current) this.visible = this.current;
    // Explicit current-frame and gap updates start a fresh interval. Merely
    // changing the repeat limit must not discard time already spent on a frame.
    if (state || current || (frame === this.current + 1 && n(c, "z"))) {
      this.dispose();
      this.due = performance.now() + this.gaps[this.current];
      this.arm();
    }
    this.changed();
  }
  updated(index: number, gap: number, added: boolean) {
    this.gaps[index] = gap ? Math.max(0, gap) : (this.gaps[index] ?? 40);
    if (!added && index === this.current)
      this.due = performance.now() + this.gaps[index];
    this.dispose();
    this.arm();
    this.changed();
  }
  deleted(index: number) {
    this.gaps.splice(index, 1);
    if (index < this.visible) this.visible--;
    else if (index === this.visible)
      this.visible = Math.min(index, this.gaps.length - 1);
    if (index < this.current) this.current--;
    else if (index === this.current)
      this.current = Math.min(index, this.gaps.length - 1);
    this.dispose();
    this.due = performance.now() + this.gaps[this.current];
    this.arm();
    this.changed();
  }
  private advance(): boolean {
    if (this.current + 1 < this.gaps.length) {
      this.current++;
      return true;
    }
    if (this.state === 2) return false; // resume only when another frame arrives
    this.loops++;
    if (this.limit > 1 && this.loops >= this.limit - 1) {
      this.state = 1;
      this.loops = 0;
      return false;
    }
    this.current = 0;
    return true;
  }
  private arm() {
    if (this.state === 1 || !this.gaps.length) return;
    let skipped = 0;
    while (this.gaps[this.current] === 0 || this.due <= performance.now()) {
      if (!this.advance()) return;
      this.due = performance.now() + this.gaps[this.current];
      // All-gapless animations remain dormant, not a zero-delay busy loop.
      if (++skipped > this.gaps.length) return;
    }
    this.visible = this.current;
    this.timer = setTimeout(
      () => {
        this.timer = undefined;
        this.arm();
        this.changed();
      },
      Math.max(1, this.due - performance.now()),
    );
  }
}
