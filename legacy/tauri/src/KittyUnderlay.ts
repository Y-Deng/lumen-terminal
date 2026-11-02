import type { Terminal } from "@xterm/xterm";

interface Renderer {
  _gl?: WebGL2RenderingContext;
  _rectangleRenderer?: { value?: { renderBackgrounds(): void } };
}
/** Pinned xterm adapter: insert graphics between its background and glyph passes.
 * Never hide/repaint text, and never change the terminal's buffer attributes.
 * GL bindings are restored because xterm caches atlas texture bindings.
 */
export class KittyUnderlay {
  readonly canvas = document.createElement("canvas");
  private renderer?: Renderer;
  private rectangles?: { renderBackgrounds(): void };
  private gl?: WebGL2RenderingContext;
  private unhook?: () => void;
  private style = document.createElement("style");
  private screen: HTMLElement;
  active = false;
  dom = false;
  constructor(
    private term: Terminal,
    private prepare: () => void,
  ) {
    this.screen = term.element!.querySelector(".xterm-screen")!;
    this.canvas.className = "lumen-kitty-underlay";
    Object.assign(this.canvas.style, {
      position: "absolute",
      left: "0",
      top: "0",
      pointerEvents: "none",
      zIndex: "0",
    });
    this.style.textContent = `.lumen-kitty-undertext .xterm-rows {position:relative;z-index:1;background:transparent!important}
      .lumen-kitty-undertext .xterm-rows>div,.lumen-kitty-undertext .xterm-rows span {background-color:transparent!important}`;
    this.screen.append(this.canvas, this.style);
  }
  sync() {
    const renderer = (
      this.term as unknown as {
        _core: { _renderService: { _renderer: { value: Renderer } } };
      }
    )._core._renderService._renderer.value;
    this.dom = !renderer?._gl;
    this.screen.classList.toggle(
      "lumen-kitty-undertext",
      this.dom && this.active,
    );
    this.canvas.style.display = this.dom && this.active ? "block" : "none";
    const gl = renderer?._gl,
      rectangles = renderer?._rectangleRenderer?.value;
    // xterm replaces its rectangle pass after a DPI change or GL restore,
    // even when the outer WebglRenderer object itself stays the same.
    if (
      renderer === this.renderer &&
      rectangles === this.rectangles &&
      gl === this.gl
    )
      return false;
    this.unhook?.();
    this.unhook = undefined;
    this.renderer = renderer;
    this.rectangles = rectangles;
    this.gl = gl;
    if (!gl || !rectangles) return true;
    const shader = (type: number, source: string) => {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, source);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
        gl.deleteShader(s);
        throw new Error("Kitty compositor shader failed");
      }
      return s;
    };
    const vertex = shader(
      gl.VERTEX_SHADER,
      `#version 300 es
      out vec2 uv;
      void main(){vec2 p=vec2(float(gl_VertexID&1),float(gl_VertexID>>1));uv=vec2(p.x,1.-p.y);gl_Position=vec4(p*2.-1.,0.,1.);}`,
    );
    const fragment = shader(
      gl.FRAGMENT_SHADER,
      `#version 300 es
      precision mediump float;in vec2 uv;uniform sampler2D image;out vec4 color;
      void main(){color=texture(image,uv);}`,
    );
    const program = gl.createProgram()!;
    gl.attachShader(program, vertex);
    gl.attachShader(program, fragment);
    gl.linkProgram(program);
    gl.deleteShader(vertex);
    gl.deleteShader(fragment);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      gl.deleteProgram(program);
      throw new Error("Kitty compositor link failed");
    }
    const texture = gl.createTexture()!,
      vao = gl.createVertexArray()!;
    const original = rectangles.renderBackgrounds;
    let painted = false;
    const wrapped = () => {
      // A reset can leave xterm's all-blank background model unchanged. Its
      // cached rectangle pass alone need not erase pixels we added externally.
      if ((this.active || painted) && !gl.isContextLost()) {
        const color = (
          this.term as unknown as {
            _core: {
              _themeService: { colors: { background: { rgba: number } } };
            };
          }
        )._core._themeService.colors.background.rgba;
        const previous = gl.getParameter(gl.COLOR_CLEAR_VALUE);
        gl.clearColor(
          (color >>> 24) / 255,
          ((color >>> 16) & 255) / 255,
          ((color >>> 8) & 255) / 255,
          (color & 255) / 255,
        );
        gl.clear(gl.COLOR_BUFFER_BIT);
        gl.clearColor(previous[0], previous[1], previous[2], previous[3]);
      }
      painted = this.active;
      original.call(rectangles);
      if (!this.active || gl.isContextLost()) return;
      this.prepare();
      const activeTexture = gl.getParameter(gl.ACTIVE_TEXTURE),
        oldProgram = gl.getParameter(gl.CURRENT_PROGRAM),
        oldVao = gl.getParameter(gl.VERTEX_ARRAY_BINDING);
      gl.activeTexture(gl.TEXTURE0);
      const binding = gl.getParameter(gl.TEXTURE_BINDING_2D),
        premultiply = gl.getParameter(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL),
        flip = gl.getParameter(gl.UNPACK_FLIP_Y_WEBGL);
      const blend = gl.isEnabled(gl.BLEND),
        factors = [
          gl.BLEND_SRC_RGB,
          gl.BLEND_DST_RGB,
          gl.BLEND_SRC_ALPHA,
          gl.BLEND_DST_ALPHA,
        ].map((p) => gl.getParameter(p));
      try {
        gl.bindTexture(gl.TEXTURE_2D, texture);
        gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, 0);
        gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 0);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        gl.texImage2D(
          gl.TEXTURE_2D,
          0,
          gl.RGBA,
          gl.RGBA,
          gl.UNSIGNED_BYTE,
          this.canvas,
        );
        gl.useProgram(program);
        gl.bindVertexArray(vao);
        gl.uniform1i(gl.getUniformLocation(program, "image"), 0);
        gl.enable(gl.BLEND);
        gl.blendFuncSeparate(
          gl.SRC_ALPHA,
          gl.ONE_MINUS_SRC_ALPHA,
          gl.ONE,
          gl.ONE_MINUS_SRC_ALPHA,
        );
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      } finally {
        gl.blendFuncSeparate(factors[0], factors[1], factors[2], factors[3]);
        if (!blend) gl.disable(gl.BLEND);
        gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, premultiply);
        gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, flip);
        gl.bindTexture(gl.TEXTURE_2D, binding);
        gl.activeTexture(activeTexture);
        gl.useProgram(oldProgram);
        gl.bindVertexArray(oldVao);
      }
    };
    rectangles.renderBackgrounds = wrapped;
    this.unhook = () => {
      if (rectangles.renderBackgrounds === wrapped)
        rectangles.renderBackgrounds = original;
      gl.deleteTexture(texture);
      gl.deleteVertexArray(vao);
      gl.deleteProgram(program);
    };
    return true;
  }
  dispose() {
    this.unhook?.();
    this.canvas.remove();
    this.style.remove();
    this.screen.classList.remove("lumen-kitty-undertext");
  }
}
