//! LaTeX of a formula as `MathML`, which the window's browser draws (design `notes-writing.md` §2),
//! the hints for writing formulas (§3), and a symbol as the paper prints it written as LaTeX.
//!
//! Nothing is lost: a command that cannot be drawn is shown as written and named. The output is
//! always well-formed, with `<`, `>`, `&` and quotes escaped, so a note can never inject markup.

use std::fmt::Write as _;

use unicode_normalization::UnicodeNormalization;

/// A formula as `MathML`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    /// `<math>…</math>`.
    pub mathml: String,
    /// Commands that could not be drawn, as written (`\foo`), each once.
    pub unknown: Vec<String>,
}

/// A hint for writing a formula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    /// The command, as written (`\frac`).
    pub latex: String,
    /// What is inserted; every `#` is a place to fill.
    pub insert: String,
    /// What it is, in a few words.
    pub about: String,
    /// Its kind: greek, operator, relation, arrow, big, function, structure, accent, font, space,
    /// delimiter, environment, symbol.
    pub group: &'static str,
    /// A small drawing of it.
    pub preview: String,
}

/// How a command is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum K {
    /// A letter or a symbol (`mi`).
    I,
    /// An operator or a relation (`mo`).
    O,
    /// A big operator with limits under and over (`∑`).
    B,
    /// An integral: limits as scripts.
    N,
    /// A function with limits under it (`lim`, `max`).
    L,
    /// A function (`sin`).
    F,
}

/// Commands that stand for one thing: name, text, kind, group, what it is.
const SYMBOLS: &[(&str, &str, K, &str, &str)] = &[
    ("alpha", "α", K::I, "greek", "Greek small alpha"),
    ("beta", "β", K::I, "greek", "Greek small beta"),
    ("gamma", "γ", K::I, "greek", "Greek small gamma"),
    ("delta", "δ", K::I, "greek", "Greek small delta"),
    ("epsilon", "ϵ", K::I, "greek", "Greek small epsilon"),
    (
        "varepsilon",
        "ε",
        K::I,
        "greek",
        "Greek small epsilon, curly",
    ),
    ("zeta", "ζ", K::I, "greek", "Greek small zeta"),
    ("eta", "η", K::I, "greek", "Greek small eta"),
    ("theta", "θ", K::I, "greek", "Greek small theta"),
    ("vartheta", "ϑ", K::I, "greek", "Greek small theta, curly"),
    ("iota", "ι", K::I, "greek", "Greek small iota"),
    ("kappa", "κ", K::I, "greek", "Greek small kappa"),
    ("lambda", "λ", K::I, "greek", "Greek small lambda"),
    ("mu", "μ", K::I, "greek", "Greek small mu"),
    ("nu", "ν", K::I, "greek", "Greek small nu"),
    ("xi", "ξ", K::I, "greek", "Greek small xi"),
    ("pi", "π", K::I, "greek", "Greek small pi"),
    ("varpi", "ϖ", K::I, "greek", "Greek small pi, curly"),
    ("rho", "ρ", K::I, "greek", "Greek small rho"),
    ("varrho", "ϱ", K::I, "greek", "Greek small rho, curly"),
    ("sigma", "σ", K::I, "greek", "Greek small sigma"),
    ("varsigma", "ς", K::I, "greek", "Greek small final sigma"),
    ("tau", "τ", K::I, "greek", "Greek small tau"),
    ("upsilon", "υ", K::I, "greek", "Greek small upsilon"),
    ("phi", "ϕ", K::I, "greek", "Greek small phi"),
    ("varphi", "φ", K::I, "greek", "Greek small phi, curly"),
    ("chi", "χ", K::I, "greek", "Greek small chi"),
    ("psi", "ψ", K::I, "greek", "Greek small psi"),
    ("omega", "ω", K::I, "greek", "Greek small omega"),
    ("Gamma", "Γ", K::I, "greek", "Greek capital gamma"),
    ("Delta", "Δ", K::I, "greek", "Greek capital delta"),
    ("Theta", "Θ", K::I, "greek", "Greek capital theta"),
    ("Lambda", "Λ", K::I, "greek", "Greek capital lambda"),
    ("Xi", "Ξ", K::I, "greek", "Greek capital xi"),
    ("Pi", "Π", K::I, "greek", "Greek capital pi"),
    ("Sigma", "Σ", K::I, "greek", "Greek capital sigma"),
    ("Upsilon", "Υ", K::I, "greek", "Greek capital upsilon"),
    ("Phi", "Φ", K::I, "greek", "Greek capital phi"),
    ("Psi", "Ψ", K::I, "greek", "Greek capital psi"),
    ("Omega", "Ω", K::I, "greek", "Greek capital omega"),
    ("partial", "∂", K::I, "symbol", "partial derivative"),
    ("nabla", "∇", K::I, "symbol", "nabla, gradient"),
    ("infty", "∞", K::I, "symbol", "infinity"),
    ("ell", "ℓ", K::I, "symbol", "script small l"),
    ("hbar", "ħ", K::I, "symbol", "reduced Planck constant"),
    ("emptyset", "∅", K::I, "symbol", "empty set"),
    ("varnothing", "∅", K::I, "symbol", "empty set"),
    ("aleph", "ℵ", K::I, "symbol", "aleph"),
    ("Re", "ℜ", K::I, "symbol", "real part"),
    ("Im", "ℑ", K::I, "symbol", "imaginary part"),
    ("angle", "∠", K::I, "symbol", "angle"),
    ("triangle", "△", K::I, "symbol", "triangle"),
    ("square", "□", K::I, "symbol", "a box"),
    ("Box", "□", K::I, "symbol", "a box"),
    ("degree", "°", K::I, "symbol", "degree"),
    ("prime", "′", K::O, "symbol", "prime"),
    ("forall", "∀", K::O, "symbol", "for all"),
    ("exists", "∃", K::O, "symbol", "there exists"),
    ("neg", "¬", K::O, "symbol", "not"),
    ("pm", "±", K::O, "operator", "plus or minus"),
    ("mp", "∓", K::O, "operator", "minus or plus"),
    ("times", "×", K::O, "operator", "times"),
    ("div", "÷", K::O, "operator", "divided by"),
    ("cdot", "⋅", K::O, "operator", "centred dot, product"),
    ("ast", "∗", K::O, "operator", "asterisk, convolution"),
    ("star", "⋆", K::O, "operator", "star"),
    ("circ", "∘", K::O, "operator", "ring, composition"),
    ("bullet", "∙", K::O, "operator", "bullet"),
    ("oplus", "⊕", K::O, "operator", "circled plus"),
    (
        "otimes",
        "⊗",
        K::O,
        "operator",
        "circled times, tensor product",
    ),
    ("odot", "⊙", K::O, "operator", "circled dot"),
    ("cup", "∪", K::O, "operator", "union"),
    ("cap", "∩", K::O, "operator", "intersection"),
    ("setminus", "∖", K::O, "operator", "set minus"),
    ("wedge", "∧", K::O, "operator", "and, wedge product"),
    ("land", "∧", K::O, "operator", "and"),
    ("vee", "∨", K::O, "operator", "or"),
    ("lor", "∨", K::O, "operator", "or"),
    ("cdots", "⋯", K::O, "operator", "dots, centred"),
    ("ldots", "…", K::O, "operator", "dots, low"),
    ("dots", "…", K::O, "operator", "dots"),
    ("vdots", "⋮", K::O, "operator", "dots, vertical"),
    ("ddots", "⋱", K::O, "operator", "dots, diagonal"),
    ("le", "≤", K::O, "relation", "less than or equal"),
    ("leq", "≤", K::O, "relation", "less than or equal"),
    ("ge", "≥", K::O, "relation", "greater than or equal"),
    ("geq", "≥", K::O, "relation", "greater than or equal"),
    ("ne", "≠", K::O, "relation", "not equal"),
    ("neq", "≠", K::O, "relation", "not equal"),
    ("ll", "≪", K::O, "relation", "much less than"),
    ("gg", "≫", K::O, "relation", "much greater than"),
    ("approx", "≈", K::O, "relation", "approximately equal"),
    ("sim", "∼", K::O, "relation", "similar, scales as"),
    ("simeq", "≃", K::O, "relation", "asymptotically equal"),
    ("cong", "≅", K::O, "relation", "congruent"),
    ("equiv", "≡", K::O, "relation", "identical, defined as"),
    ("propto", "∝", K::O, "relation", "proportional to"),
    ("coloneqq", "≔", K::O, "relation", "defined as"),
    ("triangleq", "≜", K::O, "relation", "defined as"),
    ("doteq", "≐", K::O, "relation", "approaches the limit"),
    ("in", "∈", K::O, "relation", "element of"),
    ("notin", "∉", K::O, "relation", "not an element of"),
    ("ni", "∋", K::O, "relation", "contains as element"),
    ("subset", "⊂", K::O, "relation", "subset"),
    ("subseteq", "⊆", K::O, "relation", "subset or equal"),
    ("supset", "⊃", K::O, "relation", "superset"),
    ("supseteq", "⊇", K::O, "relation", "superset or equal"),
    ("perp", "⊥", K::O, "relation", "perpendicular"),
    ("parallel", "∥", K::O, "relation", "parallel"),
    ("mid", "∣", K::O, "relation", "divides, such that"),
    ("to", "→", K::O, "arrow", "tends to"),
    ("rightarrow", "→", K::O, "arrow", "arrow right"),
    ("leftarrow", "←", K::O, "arrow", "arrow left"),
    ("gets", "←", K::O, "arrow", "is assigned"),
    ("leftrightarrow", "↔", K::O, "arrow", "arrow both ways"),
    ("longrightarrow", "⟶", K::O, "arrow", "long arrow right"),
    ("Rightarrow", "⇒", K::O, "arrow", "implies"),
    ("Leftarrow", "⇐", K::O, "arrow", "is implied by"),
    ("Leftrightarrow", "⇔", K::O, "arrow", "if and only if"),
    ("implies", "⟹", K::O, "arrow", "implies"),
    ("iff", "⟺", K::O, "arrow", "if and only if"),
    ("mapsto", "↦", K::O, "arrow", "maps to"),
    ("uparrow", "↑", K::O, "arrow", "arrow up"),
    ("downarrow", "↓", K::O, "arrow", "arrow down"),
    ("langle", "⟨", K::O, "delimiter", "angle bracket, left"),
    ("rangle", "⟩", K::O, "delimiter", "angle bracket, right"),
    ("lfloor", "⌊", K::O, "delimiter", "floor, left"),
    ("rfloor", "⌋", K::O, "delimiter", "floor, right"),
    ("lceil", "⌈", K::O, "delimiter", "ceiling, left"),
    ("rceil", "⌉", K::O, "delimiter", "ceiling, right"),
    ("vert", "|", K::O, "delimiter", "vertical bar"),
    ("lvert", "|", K::O, "delimiter", "vertical bar, left"),
    ("rvert", "|", K::O, "delimiter", "vertical bar, right"),
    ("Vert", "‖", K::O, "delimiter", "double bar, norm"),
    ("lVert", "‖", K::O, "delimiter", "double bar, left"),
    ("rVert", "‖", K::O, "delimiter", "double bar, right"),
    ("lbrace", "{", K::O, "delimiter", "brace, left"),
    ("rbrace", "}", K::O, "delimiter", "brace, right"),
    ("lbrack", "[", K::O, "delimiter", "bracket, left"),
    ("rbrack", "]", K::O, "delimiter", "bracket, right"),
    ("sum", "∑", K::B, "big", "sum"),
    ("prod", "∏", K::B, "big", "product"),
    ("coprod", "∐", K::B, "big", "coproduct"),
    ("bigcup", "⋃", K::B, "big", "union of many"),
    ("bigcap", "⋂", K::B, "big", "intersection of many"),
    ("bigoplus", "⨁", K::B, "big", "direct sum"),
    ("bigotimes", "⨂", K::B, "big", "tensor product of many"),
    ("bigvee", "⋁", K::B, "big", "or of many"),
    ("bigwedge", "⋀", K::B, "big", "and of many"),
    ("int", "∫", K::N, "big", "integral"),
    ("iint", "∬", K::N, "big", "double integral"),
    ("iiint", "∭", K::N, "big", "triple integral"),
    ("oint", "∮", K::N, "big", "contour integral"),
    ("lim", "lim", K::L, "function", "limit"),
    ("limsup", "lim sup", K::L, "function", "limit superior"),
    ("liminf", "lim inf", K::L, "function", "limit inferior"),
    ("max", "max", K::L, "function", "maximum"),
    ("min", "min", K::L, "function", "minimum"),
    ("sup", "sup", K::L, "function", "supremum"),
    ("inf", "inf", K::L, "function", "infimum"),
    (
        "argmax",
        "arg max",
        K::L,
        "function",
        "argument of the maximum",
    ),
    (
        "argmin",
        "arg min",
        K::L,
        "function",
        "argument of the minimum",
    ),
    ("det", "det", K::L, "function", "determinant"),
    ("Pr", "Pr", K::L, "function", "probability"),
    ("sin", "sin", K::F, "function", "sine"),
    ("cos", "cos", K::F, "function", "cosine"),
    ("tan", "tan", K::F, "function", "tangent"),
    ("cot", "cot", K::F, "function", "cotangent"),
    ("sec", "sec", K::F, "function", "secant"),
    ("csc", "csc", K::F, "function", "cosecant"),
    ("sinh", "sinh", K::F, "function", "hyperbolic sine"),
    ("cosh", "cosh", K::F, "function", "hyperbolic cosine"),
    ("tanh", "tanh", K::F, "function", "hyperbolic tangent"),
    ("coth", "coth", K::F, "function", "hyperbolic cotangent"),
    ("arcsin", "arcsin", K::F, "function", "inverse sine"),
    ("arccos", "arccos", K::F, "function", "inverse cosine"),
    ("arctan", "arctan", K::F, "function", "inverse tangent"),
    ("exp", "exp", K::F, "function", "exponential"),
    ("log", "log", K::F, "function", "logarithm"),
    ("ln", "ln", K::F, "function", "natural logarithm"),
    ("lg", "lg", K::F, "function", "logarithm base 10"),
    ("arg", "arg", K::F, "function", "argument"),
    ("dim", "dim", K::F, "function", "dimension"),
    ("ker", "ker", K::F, "function", "kernel"),
    ("deg", "deg", K::F, "function", "degree"),
    ("gcd", "gcd", K::F, "function", "greatest common divisor"),
    ("tr", "tr", K::F, "function", "trace"),
    ("diag", "diag", K::F, "function", "diagonal matrix"),
    ("sgn", "sgn", K::F, "function", "sign"),
    ("erf", "erf", K::F, "function", "error function"),
    ("mod", "mod", K::F, "function", "modulo"),
];

/// Commands with arguments or a body, for the hints: command, insert, group, what it is.
const STRUCTURES: &[(&str, &str, &str, &str)] = &[
    ("\\frac", "\\frac{#}{#}", "structure", "fraction"),
    (
        "\\dfrac",
        "\\dfrac{#}{#}",
        "structure",
        "fraction, full size",
    ),
    ("\\sqrt", "\\sqrt{#}", "structure", "square root"),
    ("\\sqrt[n]", "\\sqrt[#]{#}", "structure", "n-th root"),
    (
        "\\binom",
        "\\binom{#}{#}",
        "structure",
        "binomial coefficient",
    ),
    (
        "\\left(",
        "\\left( # \\right)",
        "delimiter",
        "brackets that grow",
    ),
    (
        "\\left[",
        "\\left[ # \\right]",
        "delimiter",
        "square brackets that grow",
    ),
    (
        "\\left|",
        "\\left| # \\right|",
        "delimiter",
        "bars that grow, absolute value",
    ),
    (
        "\\left\\{",
        "\\left\\{ # \\right\\}",
        "delimiter",
        "braces that grow",
    ),
    ("\\hat", "\\hat{#}", "accent", "hat, estimate"),
    ("\\bar", "\\bar{#}", "accent", "bar, mean"),
    (
        "\\overline",
        "\\overline{#}",
        "accent",
        "line over, average",
    ),
    ("\\underline", "\\underline{#}", "accent", "line under"),
    ("\\dot", "\\dot{#}", "accent", "dot, time derivative"),
    (
        "\\ddot",
        "\\ddot{#}",
        "accent",
        "two dots, second derivative",
    ),
    ("\\vec", "\\vec{#}", "accent", "arrow, vector"),
    ("\\tilde", "\\tilde{#}", "accent", "tilde"),
    (
        "\\overbrace",
        "\\overbrace{#}^{#}",
        "accent",
        "brace over, with a label",
    ),
    (
        "\\underbrace",
        "\\underbrace{#}_{#}",
        "accent",
        "brace under, with a label",
    ),
    (
        "\\overset",
        "\\overset{#}{#}",
        "structure",
        "something over a symbol",
    ),
    (
        "\\underset",
        "\\underset{#}{#}",
        "structure",
        "something under a symbol",
    ),
    ("\\mathrm", "\\mathrm{#}", "font", "upright letters"),
    ("\\mathbf", "\\mathbf{#}", "font", "bold letters, vectors"),
    (
        "\\boldsymbol",
        "\\boldsymbol{#}",
        "font",
        "bold italic, bold Greek",
    ),
    ("\\mathit", "\\mathit{#}", "font", "italic letters"),
    ("\\mathcal", "\\mathcal{#}", "font", "script capitals"),
    (
        "\\mathbb",
        "\\mathbb{#}",
        "font",
        "double-struck, number sets",
    ),
    ("\\mathfrak", "\\mathfrak{#}", "font", "fraktur letters"),
    ("\\mathsf", "\\mathsf{#}", "font", "sans-serif letters"),
    ("\\text", "\\text{#}", "font", "ordinary text"),
    (
        "\\operatorname",
        "\\operatorname{#}",
        "font",
        "a named function",
    ),
    ("\\quad", "\\quad", "space", "space, 1 em"),
    ("\\qquad", "\\qquad", "space", "space, 2 em"),
    ("\\,", "\\,", "space", "thin space"),
    ("\\;", "\\;", "space", "thick space"),
    (
        "\\begin{pmatrix}",
        "\\begin{pmatrix} # & # \\\\ # & # \\end{pmatrix}",
        "environment",
        "matrix in brackets",
    ),
    (
        "\\begin{bmatrix}",
        "\\begin{bmatrix} # & # \\\\ # & # \\end{bmatrix}",
        "environment",
        "matrix in square brackets",
    ),
    (
        "\\begin{vmatrix}",
        "\\begin{vmatrix} # & # \\\\ # & # \\end{vmatrix}",
        "environment",
        "determinant",
    ),
    (
        "\\begin{cases}",
        "\\begin{cases} # & # \\\\ # & # \\end{cases}",
        "environment",
        "cases",
    ),
    (
        "\\begin{aligned}",
        "\\begin{aligned} # &= # \\\\ &= # \\end{aligned}",
        "environment",
        "lines aligned at =",
    ),
];

fn symbol(name: &str) -> Option<(&'static str, K)> {
    SYMBOLS.iter().find(|s| s.0 == name).map(|s| (s.1, s.2))
}

/// The mark an accent puts over (or under) its symbol, and whether it grows with it.
fn accent(name: &str) -> Option<(char, bool, bool)> {
    // (mark, stretchy, under)
    Some(match name {
        "hat" => ('^', false, false),
        "widehat" => ('^', true, false),
        "bar" => ('\u{af}', false, false),
        "overline" => ('\u{203e}', true, false),
        "underline" => ('_', true, true),
        "dot" => ('\u{2d9}', false, false),
        "ddot" => ('\u{a8}', false, false),
        "dddot" => ('\u{20db}', false, false),
        "vec" => ('\u{2192}', false, false),
        "overrightarrow" => ('\u{2192}', true, false),
        "overleftarrow" => ('\u{2190}', true, false),
        "tilde" => ('\u{2dc}', false, false),
        "widetilde" => ('\u{2dc}', true, false),
        "check" => ('\u{2c7}', false, false),
        "breve" => ('\u{2d8}', false, false),
        "acute" => ('\u{b4}', false, false),
        "grave" => ('`', false, false),
        "mathring" => ('\u{2da}', false, false),
        "overbrace" => ('\u{23de}', true, false),
        "underbrace" => ('\u{23df}', true, true),
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Font {
    Roman,
    Bold,
    Italic,
    BoldItalic,
    Script,
    Fraktur,
    Double,
    Sans,
    Mono,
}

fn font(name: &str) -> Option<Font> {
    Some(match name {
        "mathrm" | "rm" | "mathup" | "mathnormal" => Font::Roman,
        "mathbf" | "bf" => Font::Bold,
        "mathit" | "it" => Font::Italic,
        "boldsymbol" | "bm" | "pmb" => Font::BoldItalic,
        "mathcal" | "mathscr" | "cal" => Font::Script,
        "mathfrak" => Font::Fraktur,
        "mathbb" | "Bbb" => Font::Double,
        "mathsf" | "sf" => Font::Sans,
        "mathtt" | "tt" => Font::Mono,
        _ => return None,
    })
}

/// A letter or digit in a font, as a mathematical alphanumeric character.
fn styled(c: char, f: Font) -> char {
    let holes: &[(char, char)] = match f {
        Font::Italic => &[('h', 'ℎ')],
        Font::Script => &[
            ('B', 'ℬ'),
            ('E', 'ℰ'),
            ('F', 'ℱ'),
            ('H', 'ℋ'),
            ('I', 'ℐ'),
            ('L', 'ℒ'),
            ('M', 'ℳ'),
            ('R', 'ℛ'),
            ('e', 'ℯ'),
            ('g', 'ℊ'),
            ('o', 'ℴ'),
        ],
        Font::Fraktur => &[('C', 'ℭ'), ('H', 'ℌ'), ('I', 'ℑ'), ('R', 'ℜ'), ('Z', 'ℨ')],
        Font::Double => &[
            ('C', 'ℂ'),
            ('H', 'ℍ'),
            ('N', 'ℕ'),
            ('P', 'ℙ'),
            ('Q', 'ℚ'),
            ('R', 'ℝ'),
            ('Z', 'ℤ'),
        ],
        _ => &[],
    };
    if let Some((_, h)) = holes.iter().find(|(k, _)| *k == c) {
        return *h;
    }
    // (capital A, small a, digit 0, capital Alpha, small alpha)
    let (upper, lower, digit, gupper, glower): (u32, u32, u32, u32, u32) = match f {
        Font::Roman => return c,
        Font::Bold => (0x1D400, 0x1D41A, 0x1D7CE, 0x1D6A8, 0x1D6C2),
        Font::Italic => (0x1D434, 0x1D44E, 0, 0x1D6E2, 0x1D6FC),
        Font::BoldItalic => (0x1D468, 0x1D482, 0x1D7CE, 0x1D71C, 0x1D736),
        Font::Script => (0x1D49C, 0x1D4B6, 0, 0, 0),
        Font::Fraktur => (0x1D504, 0x1D51E, 0, 0, 0),
        Font::Double => (0x1D538, 0x1D552, 0x1D7D8, 0, 0),
        Font::Sans => (0x1D5A0, 0x1D5BA, 0x1D7E2, 0, 0),
        Font::Mono => (0x1D670, 0x1D68A, 0x1D7F6, 0, 0),
    };
    let n = c as u32;
    let to = match c {
        'A'..='Z' => upper + (n - 'A' as u32),
        'a'..='z' => lower + (n - 'a' as u32),
        '0'..='9' if digit > 0 => digit + (n - '0' as u32),
        'Α'..='Ω' if gupper > 0 => gupper + (n - 'Α' as u32),
        'α'..='ω' if glower > 0 => glower + (n - 'α' as u32),
        _ => return c,
    };
    char::from_u32(to).unwrap_or(c)
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn mrow(items: Vec<String>) -> String {
    match items.len() {
        0 => "<mrow></mrow>".to_owned(),
        1 => items.into_iter().next().unwrap_or_default(),
        _ => format!("<mrow>{}</mrow>", items.concat()),
    }
}

fn mo(text: &str) -> String {
    format!("<mo>{}</mo>", esc(text))
}

fn fence(text: &str) -> String {
    format!("<mo fence=\"true\" stretchy=\"true\">{}</mo>", esc(text))
}

/// How the scripts of a base are placed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lim {
    Scripts,
    UnderOver,
}

/// The deepest nesting drawn; deeper input is shown as written.
const DEEPEST: usize = 48;

struct P<'a> {
    s: Vec<char>,
    i: usize,
    unknown: &'a mut Vec<String>,
    font: Option<Font>,
    /// An argument without braces: one digit or one letter.
    single: bool,
    depth: usize,
}

impl P<'_> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.i += 1;
        }
    }

    /// The command at `i` (after a backslash): its name and where it ends.
    fn name_at(&self, i: usize) -> Option<(String, usize)> {
        if self.s.get(i) != Some(&'\\') {
            return None;
        }
        let mut j = i + 1;
        while self.s.get(j).is_some_and(char::is_ascii_alphabetic) {
            j += 1;
        }
        if j == i + 1 {
            let c = *self.s.get(j)?;
            return Some((c.to_string(), j + 1));
        }
        let mut name: String = self.s[i + 1..j].iter().collect();
        // `\operatorname*`, `\align*`.
        if self.s.get(j) == Some(&'*') && name == "operatorname" {
            name.push('*');
            j += 1;
        }
        Some((name, j))
    }

    fn unknown(&mut self, what: String) -> String {
        let shown = format!("<mtext>{}</mtext>", esc(&what));
        if !self.unknown.contains(&what) {
            self.unknown.push(what);
        }
        shown
    }

    fn at_stop(&self) -> bool {
        match self.peek() {
            None | Some('}' | '&') => true,
            Some('\\') => matches!(
                self.name_at(self.i).map(|n| n.0).as_deref(),
                Some("\\" | "right" | "end" | "middle" | "cr")
            ),
            _ => false,
        }
    }

    fn row(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        loop {
            self.skip_ws();
            if self.at_stop() {
                break;
            }
            let at = self.i;
            if let Some(a) = self.scripted() {
                out.push(a);
            }
            if self.i == at {
                // Never stand still.
                self.i += 1;
            }
        }
        out
    }

    /// What stops a row where nothing waits for it: shown when it means something, else dropped.
    fn stray(&mut self) -> Option<String> {
        match self.peek()? {
            '}' | '&' => {
                self.i += 1;
                None
            }
            _ => {
                let (name, end) = self.name_at(self.i)?;
                self.i = end;
                match name.as_str() {
                    "right" | "middle" => self.delimiter().map(|d| fence(&d)),
                    "end" => {
                        self.raw_group();
                        None
                    }
                    _ => None,
                }
            }
        }
    }

    /// `{…}` as a row of `MathML`.
    fn group(&mut self) -> String {
        self.i += 1; // `{`
        let font = self.font;
        self.depth += 1;
        let mut items = Vec::new();
        loop {
            items.extend(self.row());
            match self.peek() {
                Some('}') => {
                    self.i += 1;
                    break;
                }
                None => break,
                _ => items.extend(self.stray()),
            }
        }
        self.depth -= 1;
        self.font = font;
        mrow(items)
    }

    /// The text of `{…}` as written, braces in it kept; nothing when no group follows.
    fn raw_group(&mut self) -> Option<String> {
        self.skip_ws();
        if self.peek() != Some('{') {
            return None;
        }
        self.i += 1;
        let mut depth = 0usize;
        let mut out = String::new();
        while let Some(c) = self.peek() {
            self.i += 1;
            match c {
                '\\' => {
                    if let Some(n) = self.peek() {
                        self.i += 1;
                        if !"{}%$&#_".contains(n) {
                            out.push('\\');
                        }
                        out.push(n);
                    }
                }
                '{' => {
                    depth += 1;
                    out.push(c);
                }
                '}' if depth == 0 => return Some(out),
                '}' => {
                    depth -= 1;
                    out.push(c);
                }
                c => out.push(c),
            }
        }
        Some(out)
    }

    /// One argument: a group, or one thing.
    fn arg(&mut self) -> String {
        self.skip_ws();
        if self.peek() == Some('{') {
            return self.group();
        }
        if self.at_stop() {
            return "<mrow></mrow>".to_owned();
        }
        let single = self.single;
        self.single = true;
        self.depth += 1;
        let at = self.i;
        let a = self.atom().map(|a| a.0);
        if self.i == at {
            self.i += 1;
        }
        self.depth -= 1;
        self.single = single;
        a.unwrap_or_else(|| "<mrow></mrow>".to_owned())
    }

    /// Another piece of LaTeX, drawn with what is known here.
    fn nested(&mut self, src: &str) -> String {
        let mut p = P {
            s: src.chars().collect(),
            i: 0,
            unknown: self.unknown,
            font: self.font,
            single: false,
            depth: self.depth + 1,
        };
        let mut items = Vec::new();
        loop {
            items.extend(p.row());
            if p.peek().is_none() {
                break;
            }
            items.extend(p.stray());
        }
        mrow(items)
    }

    /// A thing with its sub- and superscripts.
    fn scripted(&mut self) -> Option<String> {
        let (base, mut lim) = self.atom()?;
        let (mut sub, mut sup) = (None, None);
        loop {
            self.skip_ws();
            match self.peek() {
                Some('_') if sub.is_none() => {
                    self.i += 1;
                    sub = Some(self.arg());
                }
                Some('^') if sup.is_none() => {
                    self.i += 1;
                    sup = Some(self.arg());
                }
                Some('\'') if sup.is_none() => {
                    let mut primes = String::new();
                    while self.peek() == Some('\'') {
                        self.i += 1;
                        primes.push('′');
                    }
                    sup = Some(mo(&primes));
                }
                Some('\\') => match self.name_at(self.i) {
                    Some((n, end)) if n == "limits" || n == "nolimits" => {
                        self.i = end;
                        lim = if n == "limits" {
                            Lim::UnderOver
                        } else {
                            Lim::Scripts
                        };
                    }
                    _ => break,
                },
                _ => break,
            }
        }
        let (u, o) = if lim == Lim::UnderOver {
            ("munder", "mover")
        } else {
            ("msub", "msup")
        };
        let both = if lim == Lim::UnderOver {
            "munderover"
        } else {
            "msubsup"
        };
        Some(match (sub, sup) {
            (None, None) => base,
            (Some(b), None) => format!("<{u}>{base}{b}</{u}>"),
            (None, Some(p)) => format!("<{o}>{base}{p}</{o}>"),
            (Some(b), Some(p)) => format!("<{both}>{base}{b}{p}</{both}>"),
        })
    }

    fn ident(&self, c: char) -> String {
        match self.font {
            None if c.is_uppercase() && !c.is_ascii() => {
                format!("<mi mathvariant=\"normal\">{}</mi>", esc(&c.to_string()))
            }
            None => format!("<mi>{}</mi>", esc(&c.to_string())),
            Some(Font::Roman) => format!("<mi mathvariant=\"normal\">{}</mi>", esc(&c.to_string())),
            Some(f) => format!("<mi>{}</mi>", styled(c, f)),
        }
    }

    /// One thing, without its scripts.
    #[allow(clippy::too_many_lines)] // one arm per kind of LaTeX
    fn atom(&mut self) -> Option<(String, Lim)> {
        self.skip_ws();
        let c = self.peek()?;
        if self.depth > DEEPEST {
            self.i += 1;
            return Some((
                format!("<mtext>{}</mtext>", esc(&c.to_string())),
                Lim::Scripts,
            ));
        }
        let plain = |s: String| Some((s, Lim::Scripts));
        match c {
            '{' => plain(self.group()),
            '_' | '^' => plain("<mrow></mrow>".to_owned()),
            '0'..='9' | '.'
                if c != '.' || self.s.get(self.i + 1).is_some_and(char::is_ascii_digit) =>
            {
                let mut n = String::new();
                while let Some(d) = self.peek().filter(|d| d.is_ascii_digit() || *d == '.') {
                    if self.single && !n.is_empty() {
                        break;
                    }
                    n.push(d);
                    self.i += 1;
                }
                let n: String = match self.font {
                    Some(f) => n.chars().map(|d| styled(d, f)).collect(),
                    None => n,
                };
                plain(format!("<mn>{n}</mn>"))
            }
            c if c.is_alphabetic() => {
                if self.font == Some(Font::Roman) && !self.single {
                    let mut run = String::new();
                    while let Some(l) = self.peek().filter(|l| l.is_alphabetic()) {
                        run.push(l);
                        self.i += 1;
                    }
                    if run.chars().count() > 1 {
                        return plain(format!("<mi>{}</mi>", esc(&run)));
                    }
                    return plain(self.ident(c));
                }
                self.i += 1;
                plain(self.ident(c))
            }
            '\\' => self.command(),
            '~' => {
                self.i += 1;
                plain("<mspace width=\"0.25em\"></mspace>".to_owned())
            }
            c => {
                self.i += 1;
                plain(mo(&match c {
                    '-' => "−".to_owned(),
                    '*' => "∗".to_owned(),
                    c => c.to_string(),
                }))
            }
        }
    }

    /// A delimiter after `\left`, `\right`, `\big` …; nothing for `.`.
    fn delimiter(&mut self) -> Option<String> {
        self.skip_ws();
        let c = self.peek()?;
        if c == '\\' {
            let (name, end) = self.name_at(self.i)?;
            self.i = end;
            return match name.as_str() {
                "{" | "lbrace" => Some("{".to_owned()),
                "}" | "rbrace" => Some("}".to_owned()),
                "|" => Some("‖".to_owned()),
                n => {
                    if let Some((t, K::O)) = symbol(n) {
                        Some(t.to_owned())
                    } else {
                        self.unknown(format!("\\{n}"));
                        None
                    }
                }
            };
        }
        self.i += 1;
        if c == '.' { None } else { Some(c.to_string()) }
    }

    #[allow(clippy::unnecessary_wraps)] // as the other arms of `command`
    fn space(width: &str) -> Option<(String, Lim)> {
        Some((format!("<mspace width=\"{width}\"></mspace>"), Lim::Scripts))
    }

    #[allow(clippy::too_many_lines, clippy::match_same_arms)] // one arm per kind of command
    fn command(&mut self) -> Option<(String, Lim)> {
        let (name, end) = self.name_at(self.i)?;
        self.i = end;
        let plain = |s: String| Some((s, Lim::Scripts));
        if let Some((text, kind)) = symbol(&name) {
            return match kind {
                K::I => {
                    let mut cs = text.chars();
                    match (cs.next(), cs.next()) {
                        (Some(c), None) if c.is_alphabetic() => plain(self.ident(c)),
                        _ => plain(format!("<mi mathvariant=\"normal\">{}</mi>", esc(text))),
                    }
                }
                K::O | K::N => plain(mo(text)),
                K::B => Some((mo(text), Lim::UnderOver)),
                K::L => Some((
                    format!(
                        "<mo movablelimits=\"true\" form=\"prefix\">{}</mo>",
                        esc(text)
                    ),
                    Lim::UnderOver,
                )),
                K::F => plain(format!("<mi>{}</mi>", esc(text))),
            };
        }
        if let Some((mark, stretchy, under)) = accent(&name) {
            let base = self.arg();
            let m = format!(
                "<mo stretchy=\"{stretchy}\">{}</mo>",
                esc(&mark.to_string())
            );
            let braced = name.ends_with("brace");
            let out = if under {
                format!("<munder accentunder=\"{}\">{base}{m}</munder>", !braced)
            } else {
                format!("<mover accent=\"{}\">{base}{m}</mover>", !braced)
            };
            return Some((out, if braced { Lim::UnderOver } else { Lim::Scripts }));
        }
        if let Some(f) = font(&name) {
            let was = self.font;
            self.font = Some(f);
            if name.starts_with("math")
                || matches!(name.as_str(), "boldsymbol" | "bm" | "pmb" | "Bbb")
            {
                let a = self.arg();
                self.font = was;
                return plain(a);
            }
            // `\rm`, `\bf`: to the end of the group.
            return plain("<mrow></mrow>".to_owned());
        }
        match name.as_str() {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let (a, b) = (self.arg(), self.arg());
                let f = format!("<mfrac>{a}{b}</mfrac>");
                plain(match name.as_str() {
                    "dfrac" | "cfrac" => format!("<mstyle displaystyle=\"true\">{f}</mstyle>"),
                    "tfrac" => format!("<mstyle displaystyle=\"false\">{f}</mstyle>"),
                    _ => f,
                })
            }
            "binom" | "dbinom" | "tbinom" => {
                let (a, b) = (self.arg(), self.arg());
                plain(format!(
                    "<mrow>{}<mfrac linethickness=\"0\">{a}{b}</mfrac>{}</mrow>",
                    fence("("),
                    fence(")")
                ))
            }
            "sqrt" => {
                self.skip_ws();
                let index = if self.peek() == Some('[') {
                    self.i += 1;
                    let mut raw = String::new();
                    let mut depth = 0usize;
                    while let Some(c) = self.peek() {
                        self.i += 1;
                        match c {
                            ']' if depth == 0 => break,
                            '{' => depth += 1,
                            '}' => depth = depth.saturating_sub(1),
                            _ => {}
                        }
                        raw.push(c);
                    }
                    Some(self.nested(&raw))
                } else {
                    None
                };
                let base = self.arg();
                plain(match index {
                    Some(n) => format!("<mroot>{base}{n}</mroot>"),
                    None => format!("<msqrt>{base}</msqrt>"),
                })
            }
            "text" | "textrm" | "textit" | "textbf" | "textnormal" | "textsf" | "texttt"
            | "mbox" | "hbox" | "textup" => {
                let t = match self.raw_group() {
                    Some(t) => t,
                    None => self.peek().map(|c| {
                        self.i += 1;
                        c.to_string()
                    })?,
                };
                plain(format!("<mtext>{}</mtext>", esc(&t)))
            }
            "operatorname" | "operatorname*" | "mathop" => {
                let t = self.raw_group().unwrap_or_default();
                let lim = if name == "operatorname" {
                    Lim::Scripts
                } else {
                    Lim::UnderOver
                };
                Some((format!("<mi>{}</mi>", esc(t.trim())), lim))
            }
            "," | "thinspace" => Self::space("0.1667em"),
            ":" | ">" | "medspace" => Self::space("0.2222em"),
            ";" | "thickspace" => Self::space("0.2778em"),
            "!" | "negthinspace" => Self::space("-0.1667em"),
            " " => Self::space("0.25em"),
            "enspace" => Self::space("0.5em"),
            "quad" => Self::space("1em"),
            "qquad" => Self::space("2em"),
            "hspace" | "hspace*" | "mspace" | "kern" => {
                let t = self.raw_group().unwrap_or_default();
                Self::space(&em(&t))
            }
            "{" | "}" | "%" | "$" | "#" | "&" | "_" => plain(mo(&name)),
            "|" => plain(mo("‖")),
            "\\" | "cr" | "newline" => plain("<mrow></mrow>".to_owned()),
            "left" => {
                let open = self.delimiter();
                let mut items: Vec<String> = open.iter().map(|d| fence(d)).collect();
                loop {
                    items.extend(self.row());
                    match self.name_at(self.i) {
                        Some((n, e)) if n == "right" => {
                            self.i = e;
                            items.extend(self.delimiter().map(|d| fence(&d)));
                            break;
                        }
                        Some((n, e)) if n == "middle" => {
                            self.i = e;
                            items.extend(self.delimiter().map(|d| fence(&d)));
                        }
                        _ => break,
                    }
                }
                plain(format!("<mrow>{}</mrow>", items.concat()))
            }
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "Bigl" | "biggl" | "Biggl" | "bigr"
            | "Bigr" | "biggr" | "Biggr" | "bigm" | "Bigm" | "biggm" | "Biggm" => {
                let size = match name.trim_end_matches(['l', 'r', 'm']) {
                    "big" => "1.2em",
                    "Big" => "1.8em",
                    "bigg" => "2.4em",
                    _ => "3em",
                };
                let d = self.delimiter().unwrap_or_default();
                plain(format!(
                    "<mo stretchy=\"true\" symmetric=\"true\" minsize=\"{size}\" maxsize=\"{size}\">{}</mo>",
                    esc(&d)
                ))
            }
            "begin" => plain(self.environment()),
            "not" => {
                self.skip_ws();
                let next = if self.peek() == Some('=') {
                    self.i += 1;
                    "=".to_owned()
                } else if let Some((n, e)) = self.name_at(self.i) {
                    match symbol(&n) {
                        Some((t, K::O)) => {
                            self.i = e;
                            t.to_owned()
                        }
                        _ => String::new(),
                    }
                } else {
                    match self.peek() {
                        Some(c) if !c.is_alphanumeric() => {
                            self.i += 1;
                            c.to_string()
                        }
                        _ => String::new(),
                    }
                };
                plain(mo(&if next == "=" {
                    "≠".to_owned()
                } else {
                    format!("{next}\u{338}")
                }))
            }
            "stackrel" | "overset" => {
                let (over, base) = (self.arg(), self.arg());
                plain(format!("<mover>{base}{over}</mover>"))
            }
            "underset" => {
                let (under, base) = (self.arg(), self.arg());
                plain(format!("<munder>{base}{under}</munder>"))
            }
            "boxed" | "fbox" => {
                let a = self.arg();
                plain(format!(
                    "<mrow style=\"border:1px solid;padding:0 0.2em\">{a}</mrow>"
                ))
            }
            "textcolor" => {
                self.raw_group();
                plain(self.arg())
            }
            "color" | "label" | "tag" => {
                self.raw_group();
                plain("<mrow></mrow>".to_owned())
            }
            "displaystyle" | "textstyle" | "scriptstyle" | "nonumber" | "notag" | "limits"
            | "nolimits" | "middle" | "right" => plain("<mrow></mrow>".to_owned()),
            "pmod" => {
                let a = self.arg();
                plain(format!(
                    "<mrow><mspace width=\"0.5em\"></mspace>{}<mi>mod</mi><mspace width=\"0.3333em\"></mspace>{a}{}</mrow>",
                    mo("("),
                    mo(")")
                ))
            }
            "bmod" => plain(mo("mod")),
            "end" => {
                self.raw_group();
                plain("<mrow></mrow>".to_owned())
            }
            _ => plain(self.unknown(format!("\\{name}"))),
        }
    }

    /// `\begin{name} … \end{name}` (the `\begin` is read).
    #[allow(clippy::too_many_lines)] // the table and its kinds
    fn environment(&mut self) -> String {
        let name = self.raw_group().unwrap_or_default();
        let known = matches!(
            name.as_str(),
            "matrix"
                | "pmatrix"
                | "bmatrix"
                | "Bmatrix"
                | "vmatrix"
                | "Vmatrix"
                | "smallmatrix"
                | "cases"
                | "dcases"
                | "rcases"
                | "aligned"
                | "align"
                | "align*"
                | "alignedat"
                | "gathered"
                | "gather"
                | "gather*"
                | "split"
                | "array"
                | "subarray"
                | "equation"
                | "equation*"
                | "eqnarray"
                | "eqnarray*"
                | "multline"
                | "multline*"
        );
        if !known {
            self.unknown(format!("\\begin{{{name}}}"));
        }
        if matches!(name.as_str(), "array" | "alignedat" | "subarray") {
            self.raw_group();
        }
        let mut rows: Vec<Vec<String>> = vec![Vec::new()];
        let mut cell: Vec<String> = Vec::new();
        self.depth += 1;
        loop {
            cell.extend(self.row());
            match self.peek() {
                None => break,
                Some('&') => {
                    self.i += 1;
                    if let Some(r) = rows.last_mut() {
                        r.push(mrow(std::mem::take(&mut cell)));
                    }
                    continue;
                }
                Some('}') => {
                    self.i += 1;
                    continue;
                }
                _ => {}
            }
            let Some((n, e)) = self.name_at(self.i) else {
                break;
            };
            match n.as_str() {
                "\\" | "cr" => {
                    self.i = e;
                    // `\\[2pt]`
                    self.skip_ws();
                    if self.peek() == Some('[') {
                        while let Some(c) = self.peek() {
                            self.i += 1;
                            if c == ']' {
                                break;
                            }
                        }
                    }
                    if let Some(r) = rows.last_mut() {
                        r.push(mrow(std::mem::take(&mut cell)));
                    }
                    rows.push(Vec::new());
                }
                "end" => {
                    self.i = e;
                    self.raw_group();
                    break;
                }
                _ => cell.extend(self.stray()),
            }
        }
        self.depth -= 1;
        if let Some(r) = rows.last_mut()
            && (!cell.is_empty() || !r.is_empty())
        {
            r.push(mrow(cell));
        }
        if rows.last().is_some_and(Vec::is_empty) && rows.len() > 1 {
            rows.pop();
        }
        let align = |col: usize| -> &'static str {
            match name.as_str() {
                "cases" | "dcases" | "rcases" => "left",
                "aligned" | "align" | "align*" | "alignedat" | "split" | "eqnarray"
                | "eqnarray*" => {
                    if col.is_multiple_of(2) {
                        "right"
                    } else {
                        "left"
                    }
                }
                _ => "center",
            }
        };
        let tight = matches!(
            name.as_str(),
            "aligned" | "align" | "align*" | "alignedat" | "split"
        );
        let mut table = String::from("<mtable>");
        for r in rows {
            table.push_str("<mtr>");
            for (col, c) in r.into_iter().enumerate() {
                let pad = if tight && col % 2 == 1 {
                    "padding-left:0;"
                } else {
                    ""
                };
                let pad = if tight && col % 2 == 0 {
                    "padding-right:0;"
                } else {
                    pad
                };
                let _ = write!(
                    table,
                    "<mtd style=\"text-align:{};{pad}\">{c}</mtd>",
                    align(col)
                );
            }
            table.push_str("</mtr>");
        }
        table.push_str("</mtable>");
        let (open, close) = match name.as_str() {
            "pmatrix" => ("(", ")"),
            "bmatrix" => ("[", "]"),
            "Bmatrix" => ("{", "}"),
            "vmatrix" => ("|", "|"),
            "Vmatrix" => ("‖", "‖"),
            "cases" | "dcases" => ("{", ""),
            "rcases" => ("", "}"),
            _ => ("", ""),
        };
        if open.is_empty() && close.is_empty() {
            return table;
        }
        let f = |d: &str| {
            if d.is_empty() {
                String::new()
            } else {
                fence(d)
            }
        };
        format!("<mrow>{}{table}{}</mrow>", f(open), f(close))
    }
}

/// A length of `\hspace` as em (10 pt to an em).
fn em(t: &str) -> String {
    let t = t.trim();
    let num: String = t
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    let unit = t[num.len()..].trim();
    let n: f64 = num.parse().unwrap_or(1.0);
    let em = match unit {
        "pt" => n / 10.0,
        "mm" => n / 3.5,
        "cm" => n / 0.35,
        "ex" => n / 2.0,
        "mu" => n / 18.0,
        _ => n,
    };
    format!("{:.4}em", em.clamp(-5.0, 20.0))
}

/// A formula as `MathML`. `display` is a formula on its own line (`$$…$$`).
#[must_use]
pub fn mathml(latex: &str, display: bool) -> Drawn {
    let mut unknown = Vec::new();
    let body = {
        let mut p = P {
            s: latex.chars().collect(),
            i: 0,
            unknown: &mut unknown,
            font: None,
            single: false,
            depth: 0,
        };
        let mut items = Vec::new();
        loop {
            items.extend(p.row());
            if p.peek().is_none() {
                break;
            }
            items.extend(p.stray());
        }
        items.concat()
    };
    let block = if display { " display=\"block\"" } else { "" };
    Drawn {
        mathml: format!(
            "<math{block}><semantics><mrow>{body}</mrow><annotation encoding=\"application/x-tex\">{}</annotation></semantics></math>",
            esc(latex)
        ),
        unknown,
    }
}

/// The hints for writing formulas: every one of them is drawn by [`mathml`].
#[must_use]
pub fn words() -> Vec<Word> {
    let preview = |insert: &str| mathml(&insert.replace('#', "\\square "), false).mathml;
    let mut out: Vec<Word> = STRUCTURES
        .iter()
        .map(|(latex, insert, group, about)| Word {
            latex: (*latex).to_owned(),
            insert: (*insert).to_owned(),
            about: (*about).to_owned(),
            group,
            preview: preview(insert),
        })
        .collect();
    out.extend(
        SYMBOLS
            .iter()
            .filter(|s| s.0 != "square" && s.0 != "Box")
            .map(|(name, _, kind, group, about)| {
                let insert = match kind {
                    K::B | K::N => format!("\\{name}_{{#}}^{{#}}"),
                    K::L => format!("\\{name}_{{#}}"),
                    _ => format!("\\{name}"),
                };
                Word {
                    latex: format!("\\{name}"),
                    preview: preview(&insert),
                    insert,
                    about: (*about).to_owned(),
                    group,
                }
            }),
    );
    out
}

/// A symbol as a paper prints it ("ρ", "`T_in`", "T in", "ṁ", "u′") written as LaTeX
/// (`\rho`, `T_{in}`, `\dot{m}`, `u'`).
#[must_use]
pub fn from_printed(printed: &str) -> String {
    let named = |c: char| -> String {
        SYMBOLS
            .iter()
            .rev()
            .find(|s| s.2 == K::I && s.1.chars().eq(std::iter::once(c)))
            .map_or_else(|| c.to_string(), |s| format!("\\{}", s.0))
    };
    let marks = |c: char| -> Option<&'static str> {
        Some(match c {
            '\u{307}' => "dot",
            '\u{308}' => "ddot",
            '\u{302}' | 'ˆ' => "hat",
            '\u{304}' | '\u{305}' => "bar",
            '\u{303}' => "tilde",
            '\u{20d7}' => "vec",
            _ => return None,
        })
    };
    let s: Vec<char> = printed.trim().nfd().collect();
    let mut i = 0;
    let mut accents: Vec<&str> = Vec::new();
    // A mark printed before its letter.
    while let Some(m) = s.get(i).copied().and_then(marks) {
        accents.push(m);
        i += 1;
    }
    let Some(&base) = s.get(i) else {
        return printed.trim().to_owned();
    };
    i += 1;
    while let Some(m) = s.get(i).copied().and_then(marks) {
        accents.push(m);
        i += 1;
    }
    let mut tex = named(base);
    for a in accents {
        tex = format!("\\{a}{{{tex}}}");
    }
    while let Some(c) = s.get(i).copied().filter(|c| matches!(c, '′' | '\'' | '*')) {
        tex.push(if c == '*' { '*' } else { '\'' });
        i += 1;
    }
    let after: String = s[i..].iter().collect();
    let written_apart = after.starts_with(['_', ' ', '{']);
    let rest: Vec<String> = s[i..]
        .iter()
        .filter(|c| !matches!(c, '_' | '{' | '}' | ' '))
        .map(|&c| {
            if c == '∞' {
                "\\infty".to_owned()
            } else {
                named(c)
            }
        })
        .collect();
    if rest.is_empty() {
        return tex;
    }
    // "Δp", "∂u": an operator before a symbol, not a subscript.
    if "Δδ∂∇".contains(base) && !written_apart {
        return format!("{tex} {}", from_printed(&after));
    }
    // "Re", "Nu", "Pr": a number's name.
    if base.is_ascii_uppercase()
        && !written_apart
        && rest.len() <= 2
        && after.chars().all(|c| c.is_ascii_lowercase())
    {
        return format!("\\mathrm{{{base}{after}}}");
    }
    if rest.len() == 1 {
        format!("{tex}_{}", rest[0])
    } else {
        format!("{tex}_{{{}}}", rest.concat())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(latex: &str) -> String {
        let m = mathml(latex, false).mathml;
        let start = m.find("<semantics><mrow>").map_or(0, |s| s + 17);
        let end = m.find("</mrow><annotation").unwrap_or(m.len());
        m[start..end].to_owned()
    }

    #[test]
    fn letters_numbers_and_operators() {
        assert_eq!(
            body("a+1.5=b"),
            "<mi>a</mi><mo>+</mo><mn>1.5</mn><mo>=</mo><mi>b</mi>"
        );
        assert_eq!(body("x-y"), "<mi>x</mi><mo>−</mo><mi>y</mi>");
        assert_eq!(
            body("\\alpha \\Omega"),
            "<mi>α</mi><mi mathvariant=\"normal\">Ω</mi>"
        );
        assert_eq!(body("a\\le b"), "<mi>a</mi><mo>≤</mo><mi>b</mi>");
    }

    #[test]
    fn scripts_alone_and_together() {
        assert_eq!(body("x_i"), "<msub><mi>x</mi><mi>i</mi></msub>");
        assert_eq!(body("x^{2}"), "<msup><mi>x</mi><mn>2</mn></msup>");
        assert_eq!(
            body("x_i^2"),
            "<msubsup><mi>x</mi><mi>i</mi><mn>2</mn></msubsup>"
        );
        assert_eq!(
            body("x^2_i"),
            "<msubsup><mi>x</mi><mi>i</mi><mn>2</mn></msubsup>"
        );
        assert_eq!(body("x^{10}"), "<msup><mi>x</mi><mn>10</mn></msup>");
        // Without braces only one digit is raised.
        assert_eq!(body("x^10"), "<msup><mi>x</mi><mn>1</mn></msup><mn>0</mn>");
        assert_eq!(body("f'"), "<msup><mi>f</mi><mo>′</mo></msup>");
        assert_eq!(
            body("T_{\\mathrm{in}}"),
            "<msub><mi>T</mi><mi>in</mi></msub>"
        );
    }

    #[test]
    fn fractions_roots_and_binomials() {
        assert_eq!(body("\\frac{a}{b}"), "<mfrac><mi>a</mi><mi>b</mi></mfrac>");
        assert_eq!(body("\\frac12"), "<mfrac><mn>1</mn><mn>2</mn></mfrac>");
        assert_eq!(body("\\sqrt{x}"), "<msqrt><mi>x</mi></msqrt>");
        assert_eq!(body("\\sqrt[3]{x}"), "<mroot><mi>x</mi><mn>3</mn></mroot>");
        assert!(
            body("\\binom{n}{k}")
                .contains("<mfrac linethickness=\"0\"><mi>n</mi><mi>k</mi></mfrac>")
        );
        assert!(body("\\dfrac{a}{b}").starts_with("<mstyle displaystyle=\"true\"><mfrac>"));
    }

    #[test]
    fn big_operators_functions_and_limits() {
        assert_eq!(
            body("\\sum_{i=1}^{n} x_i"),
            "<munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><msub><mi>x</mi><mi>i</mi></msub>"
        );
        assert_eq!(
            body("\\int_0^1"),
            "<msubsup><mo>∫</mo><mn>0</mn><mn>1</mn></msubsup>"
        );
        assert!(
            body("\\lim_{x\\to 0}")
                .starts_with("<munder><mo movablelimits=\"true\" form=\"prefix\">lim</mo>")
        );
        assert_eq!(body("\\sin x"), "<mi>sin</mi><mi>x</mi>");
        assert!(body("\\int\\limits_0^1").starts_with("<munderover>"));
    }

    #[test]
    fn accents_fonts_and_text() {
        assert_eq!(
            body("\\dot{m}"),
            "<mover accent=\"true\"><mi>m</mi><mo stretchy=\"false\">˙</mo></mover>"
        );
        assert!(body("\\overline{u'v'}").contains("<mo stretchy=\"true\">‾</mo>"));
        assert_eq!(body("\\mathbb{R}"), "<mi>ℝ</mi>");
        let ch = |n: u32| char::from_u32(n).unwrap_or_default();
        assert_eq!(body("\\mathbf{u}"), format!("<mi>{}</mi>", ch(0x1D42E)));
        assert_eq!(body("\\mathcal{L}"), "<mi>ℒ</mi>");
        assert_eq!(
            body("\\boldsymbol{\\tau}"),
            format!("<mi>{}</mi>", ch(0x1D749))
        );
        assert_eq!(body("\\text{if } x"), "<mtext>if </mtext><mi>x</mi>");
        assert_eq!(body("\\operatorname{Re}"), "<mi>Re</mi>");
        // The font ends with its argument.
        assert_eq!(
            body("\\mathrm{d}x"),
            "<mi mathvariant=\"normal\">d</mi><mi>x</mi>"
        );
    }

    #[test]
    fn delimiters_that_grow_and_spaces() {
        assert_eq!(
            body("\\left( x \\right)"),
            "<mrow><mo fence=\"true\" stretchy=\"true\">(</mo><mi>x</mi><mo fence=\"true\" stretchy=\"true\">)</mo></mrow>"
        );
        assert!(body("\\left. x \\right|").starts_with("<mrow><mi>x</mi>"));
        assert!(body("\\left\\{ x \\right\\}").contains(">{</mo>"));
        assert!(body("\\Big(").contains("minsize=\"1.8em\""));
        assert_eq!(
            body("a\\quad b"),
            "<mi>a</mi><mspace width=\"1em\"></mspace><mi>b</mi>"
        );
        assert!(body("a\\,b").contains("0.1667em"));
    }

    #[test]
    fn matrices_cases_and_aligned_lines() {
        let m = body("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}");
        assert!(m.starts_with("<mrow><mo fence=\"true\" stretchy=\"true\">(</mo><mtable>"));
        assert_eq!(m.matches("<mtr>").count(), 2);
        assert_eq!(m.matches("<mtd").count(), 4);
        let c = body("f = \\begin{cases} 1 & x>0 \\\\ 0 & \\text{else} \\end{cases}");
        assert!(c.contains("text-align:left"));
        assert!(c.contains("<mo fence=\"true\" stretchy=\"true\">{</mo><mtable>"));
        let a = body("\\begin{aligned} a &= b \\\\ &= c \\end{aligned}");
        assert_eq!(a.matches("<mtr>").count(), 2);
        assert!(a.contains("text-align:right"));
        // A row break at the end makes no empty row.
        assert_eq!(
            body("\\begin{matrix} a \\\\ \\end{matrix}")
                .matches("<mtr>")
                .count(),
            1
        );
    }

    #[test]
    fn unknown_commands_are_shown_and_named() {
        let d = mathml("\\foo{x} + \\bar{y} + \\foo", false);
        assert_eq!(d.unknown, vec!["\\foo".to_owned()]);
        assert!(d.mathml.contains("<mtext>\\foo</mtext>"));
        assert!(
            d.mathml.contains("<mi>x</mi>"),
            "what follows is still drawn"
        );
        let e = mathml("\\begin{tikzcd} a \\end{tikzcd}", false);
        assert_eq!(e.unknown, vec!["\\begin{tikzcd}".to_owned()]);
    }

    #[test]
    fn broken_input_is_closed_and_escaped() {
        for latex in [
            "\\frac{a",
            "x^",
            "{{{",
            "}}}",
            "\\left(",
            "\\right)",
            "\\sqrt[",
            "\\",
            "a&b",
            "\\\\",
            "\\begin{pmatrix} a",
            "\\text{a",
            "_",
            "^^",
            "x_{i",
            "\\end{cases}",
            "\\not",
        ] {
            let m = mathml(latex, false).mathml;
            assert!(well_formed(&m), "{latex}: {m}");
        }
        let m = mathml("a<b \\text{<script>&\"'}", true).mathml;
        assert!(!m.contains("<script>"), "{m}");
        assert!(m.starts_with("<math display=\"block\">"));
        assert!(well_formed(&m), "{m}");
        // Deep nesting stops at a depth instead of overflowing.
        let deep = "{".repeat(5000) + "x" + &"}".repeat(5000);
        assert!(well_formed(&mathml(&deep, false).mathml));
        let deep = "\\frac{".repeat(3000);
        assert!(well_formed(&mathml(&deep, false).mathml));
    }

    #[test]
    fn every_hint_is_drawn_without_unknowns() {
        let words = words();
        assert!(words.len() > 150);
        for w in &words {
            let d = mathml(&w.insert.replace('#', "x"), false);
            assert!(d.unknown.is_empty(), "{}: {:?}", w.latex, d.unknown);
            assert!(well_formed(&w.preview), "{}", w.latex);
            assert_ne!(w.about, "");
        }
        let frac = words
            .iter()
            .find(|w| w.latex == "\\frac")
            .map(|w| w.insert.clone());
        assert_eq!(frac.as_deref(), Some("\\frac{#}{#}"));
    }

    #[test]
    fn printed_symbols_as_latex() {
        assert_eq!(from_printed("ρ"), "\\rho");
        assert_eq!(from_printed("ε"), "\\varepsilon");
        assert_eq!(from_printed("T_in"), "T_{in}");
        assert_eq!(from_printed("T in"), "T_{in}");
        assert_eq!(from_printed("T_{\u{3b1}}"), "T_\\alpha");
        assert_eq!(from_printed("ṁ"), "\\dot{m}");
        assert_eq!(from_printed("u′"), "u'");
        assert_eq!(from_printed("Re"), "\\mathrm{Re}");
        assert_eq!(from_printed("c_p"), "c_p");
        assert_eq!(from_printed("U∞"), "U_\\infty");
        assert_eq!(from_printed("Δp"), "\\Delta p");
        assert_eq!(from_printed("ρ_{in}"), "\\rho_{in}");
        for p in ["ρ", "T_in", "ṁ", "u′", "U∞", "Δp", "Re"] {
            assert!(mathml(&from_printed(p), false).unknown.is_empty(), "{p}");
        }
    }

    /// Tags open and close in order, and no text holds a `<` or `&` that is not escaped.
    fn well_formed(m: &str) -> bool {
        let mut stack: Vec<String> = Vec::new();
        let mut rest = m;
        while let Some(start) = rest.find('<') {
            let text = &rest[..start];
            if text.contains('>')
                || text
                    .replace("&lt;", "")
                    .replace("&gt;", "")
                    .replace("&amp;", "")
                    .replace("&quot;", "")
                    .replace("&#39;", "")
                    .contains('&')
            {
                return false;
            }
            let Some(end) = rest[start..].find('>') else {
                return false;
            };
            let tag = &rest[start + 1..start + end];
            rest = &rest[start + end + 1..];
            if let Some(close) = tag.strip_prefix('/') {
                if stack.pop().as_deref() != Some(close) {
                    return false;
                }
            } else {
                let name = tag.split_whitespace().next().unwrap_or_default();
                if name.is_empty() || tag.contains('<') {
                    return false;
                }
                stack.push(name.to_owned());
            }
        }
        stack.is_empty() && !rest.contains('>')
    }
}
