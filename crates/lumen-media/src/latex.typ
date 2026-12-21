// Trusted compatibility scope for MiTeX 0.2.4. Document text cannot import files.
#let operatorname(body) = math.op(math.upright(body), limits: false)
#let operatornamewithlimits(body) = math.op(math.upright(body), limits: true)
#let mathop(body) = math.op(body, limits: true)
#let mathrel(body) = math.class("relation", body)
#let mathbin(body) = math.class("binary", body)
#let mathord(body) = math.class("normal", body)
#let bra(body) = $angle.l #body |$
#let ket(body) = $| #body angle.r$
#let braket(body) = $angle.l #body angle.r$
#let Bra(body) = math.lr(bra(body))
#let Ket(body) = math.lr(ket(body))
#let Braket(body) = math.lr(braket(body))
#let dfrac(a,b) = math.display(math.frac(a,b))
#let tfrac(a,b) = math.inline(math.frac(a,b))
#let dbinom(a,b) = math.display(math.binom(a,b))
#let tbinom(a,b) = math.inline(math.binom(a,b))
#let mitexsqrt(..args) = {
  let a = args.pos()
  if a.len() == 1 { math.sqrt(a.at(0)) } else {
    let index = a.at(0).children.slice(1,-1).join()
    math.root(index,a.at(1))
  }
}
#let mitexdisplay = math.display
#let mitexinline = math.inline
#let mitexscript = math.script
#let mitexsscript = math.sscript
#let mitexbold(body) = math.bold(math.upright(body))
#let mitexmathbf = mitexbold
#let mitexupright = math.upright
#let mitexitalic = math.italic
#let mitexsans = math.sans
#let mitexfrak = math.frak
#let mitexmono = math.mono
#let mitexcal = math.cal
#let mathscr = math.scr
#let overset(top,body) = math.attach(body,t:top)
#let underset(bottom,body) = math.attach(body,b:bottom)
#let stackrel = overset
#let substack(body) = math.equation(block:false,body)
#let mitexunderbrace = math.underbrace
#let mitexoverbrace = math.overbrace
#let mitexunderbracket = math.underbracket
#let mitexoverbracket = math.overbracket
#let negthinspace = h(-1em/6)
#let negmedspace = h(-2em/9)
#let negthickspace = h(-5em/18)
#let enspace = h(0.5em)
#let big(body) = math.lr(body,size:1.2em)
#let Big(body) = math.lr(body,size:1.8em)
#let bigg(body) = math.lr(body,size:2.4em)
#let Bigg(body) = math.lr(body,size:3em)
#let matrix = math.mat.with(delim:none)
#let pmatrix = math.mat.with(delim:"(")
#let bmatrix = math.mat.with(delim:"[")
#let Bmatrix = math.mat.with(delim:"{")
#let vmatrix = math.mat.with(delim:"|")
#let Vmatrix = math.mat.with(delim:"||")
#let smallmatrix(..rows) = math.script(matrix(..rows))
#let aligned(body) = body
#let mitexarray(arg0:none,..rows) = matrix(..rows)
#let xrightarrow(top) = math.attach(math.stretch(sym.arrow.r.long),t:top)
#let xleftarrow(top) = math.attach(math.stretch(sym.arrow.l.long),t:top)
#let xleftrightarrow(top) = math.attach(math.stretch(sym.arrow.l.r.long),t:top)
#let overleftrightarrow(body) = math.accent(body, sym.arrow.l.r)
#let bcancel(body) = math.cancel(body,inverted:true)
#let xcancel(body) = math.cancel(body,cross:true)
#let phantom = hide
#let hphantom(body) = box(height:0pt,hide(body))
#let vphantom(body) = box(width:0pt,hide(body))
#let textmath(body) = body
#let textbf = strong
#let textit = emph
#let textrm(body) = text(style:"normal",body)
#let textnormal = textrm
#let boxed(body) = context box(inset:0.2em,stroke:0.04em + text.fill,math.equation(block:false,body))
#let pmod(body) = $quad (upright("mod") space #body)$
#let literal(body) = if type(body)==str {body} else if body.has("text") {body.text} else if body.has("children") {body.children.map(literal).join()} else {""}
#let colortext(..args) = {
  let a=args.pos()
  let colors=(red:rgb("#ff0000"),green:rgb("#00ff00"),blue:rgb("#0000ff"),cyan:rgb("#00ffff"),magenta:rgb("#ff00ff"),yellow:rgb("#ffff00"),black:rgb("#000000"),white:rgb("#ffffff"))
  text(fill:colors.at(literal(a.at(-2))),a.at(-1))
}
