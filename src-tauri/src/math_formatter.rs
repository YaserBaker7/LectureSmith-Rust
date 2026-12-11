use once_cell::sync::Lazy;
use regex::Regex;

static MATH_SYMBOLS: Lazy<Vec<(&'static str, &'static str)>> = Lazy::new(|| {
    let mut list = vec![
        (r"\implies", "⟹"),
        (r"\iff", "⟺"),
        (r"\rightarrow", "→"),
        (r"\to", "→"),
        (r"\leftarrow", "←"),
        (r"\leftrightarrow", "↔"),
        (r"\Rightarrow", "⇒"),
        (r"\Leftarrow", "⇐"),
        (r"\Leftrightarrow", "⇔"),
        (r"\uparrow", "↑"),
        (r"\downarrow", "↓"),
        (r"\leq", "≤"),
        (r"\le", "≤"),
        (r"\geq", "≥"),
        (r"\ge", "≥"),
        (r"\neq", "≠"),
        (r"\ne", "≠"),
        (r"\approx", "≈"),
        (r"\equiv", "≡"),
        (r"\sim", "~"),
        (r"\pm", "±"),
        (r"\mp", "∓"),
        (r"\times", "×"),
        (r"\div", "÷"),
        (r"\cdot", "·"),
        (r"\circ", "∘"),
        (r"\infty", "∞"),
        (r"\partial", "∂"),
        (r"\nabla", "∇"),
        (r"\forall", "∀"),
        (r"\exists", "∃"),
        (r"\in", "∈"),
        (r"\notin", "∉"),
        (r"\subset", "⊂"),
        (r"\subseteq", "⊆"),
        (r"\cap", "∩"),
        (r"\cup", "∪"),
        (r"\land", "∧"),
        (r"\lor", "∨"),
        (r"\neg", "¬"),
        (r"\sum", "∑"),
        (r"\prod", "∏"),
        (r"\int", "∫"),
        (r"\alpha", "α"),
        (r"\beta", "β"),
        (r"\gamma", "γ"),
        (r"\delta", "δ"),
        (r"\epsilon", "ε"),
        (r"\varepsilon", "ε"),
        (r"\zeta", "ζ"),
        (r"\eta", "η"),
        (r"\theta", "θ"),
        (r"\vartheta", "ϑ"),
        (r"\iota", "ι"),
        (r"\kappa", "κ"),
        (r"\lambda", "λ"),
        (r"\mu", "μ"),
        (r"\nu", "ν"),
        (r"\xi", "ξ"),
        (r"\pi", "π"),
        (r"\varpi", "ϖ"),
        (r"\rho", "ρ"),
        (r"\varrho", "ϱ"),
        (r"\sigma", "σ"),
        (r"\varsigma", "ς"),
        (r"\tau", "τ"),
        (r"\upsilon", "υ"),
        (r"\phi", "φ"),
        (r"\varphi", "ϕ"),
        (r"\chi", "χ"),
        (r"\psi", "ψ"),
        (r"\omega", "ω"),
        (r"\Gamma", "Γ"),
        (r"\Delta", "Δ"),
        (r"\Theta", "Θ"),
        (r"\Lambda", "Λ"),
        (r"\Xi", "Ξ"),
        (r"\Pi", "Π"),
        (r"\Sigma", "Σ"),
        (r"\Upsilon", "Υ"),
        (r"\Phi", "Φ"),
        (r"\Psi", "Ψ"),
        (r"\Omega", "Ω"),
        (r"\,", " "),
        (r"\;", " "),
        (r"\:", " "),
        (r"\!", ""),
        (r"\quad", "  "),
        (r"\qquad", "    "),
        (r"\\", "\n"),
    ];
    list.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    list
});

static SUP_BRACED_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\^\{([0-9a-zA-Z+\-]+)\}").unwrap());
static SUB_BRACED_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"_\{([0-9a-zA-Z+\-]+)\}").unwrap());
static SUP_SINGLE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\^([0-9a-zA-Z])").unwrap());
static SUB_SINGLE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"_([0-9a-zA-Z])").unwrap());
static MULTI_SPACE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"[ \t]+").unwrap());
static DISPLAY_MATH_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)\$\$(.+?)\$\$").unwrap());

fn to_superscript(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '0' => '⁰',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            '9' => '⁹',
            '+' => '⁺',
            '-' => '⁻',
            '=' => '⁼',
            '(' => '⁽',
            ')' => '⁾',
            'n' => 'ⁿ',
            'i' => 'ⁱ',
            'x' => 'ˣ',
            other => other,
        })
        .collect()
}

fn to_subscript(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '0' => '₀',
            '1' => '₁',
            '2' => '₂',
            '3' => '₃',
            '4' => '₄',
            '5' => '₅',
            '6' => '₆',
            '7' => '₇',
            '8' => '₈',
            '9' => '₉',
            '+' => '₊',
            '-' => '₋',
            '=' => '₌',
            '(' => '₍',
            ')' => '₎',
            'a' => 'ₐ',
            'e' => 'ₑ',
            'h' => 'ₕ',
            'i' => 'ᵢ',
            'j' => 'ⱼ',
            'k' => 'ₖ',
            'l' => 'ₗ',
            'm' => 'ₘ',
            'n' => 'ₙ',
            'o' => 'ₒ',
            'p' => 'ₚ',
            'r' => 'ᵣ',
            's' => 'ₛ',
            't' => 'ₜ',
            'u' => 'ᵤ',
            'v' => 'ᵥ',
            'x' => 'ₓ',
            other => other,
        })
        .collect()
}

fn read_balanced_braces(input: &str, start_byte: usize) -> Option<(String, usize)> {
    let bytes = input.as_bytes();
    let mut i = start_byte;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() || bytes[i] != b'{' {
        return None;
    }

    let mut depth = 0usize;
    let content_start = i + 1;
    for (rel_idx, ch) in input[i..].char_indices() {
        let abs = i + rel_idx;
        if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth -= 1;
            if depth == 0 {
                return Some((input[content_start..abs].to_string(), abs + 1));
            }
        }
    }
    None
}

fn replace_single_arg_command(mut input: String, command: &str, fmt: impl Fn(&str) -> String) -> String {
    let prefix = format!("{command}{{");
    let mut idx = 0;
    while let Some(rel) = input[idx..].find(&prefix) {
        let pos = idx + rel;
        if let Some((inner, end_idx)) = read_balanced_braces(&input, pos + command.len()) {
            let replacement = fmt(&inner);
            input.replace_range(pos..end_idx, &replacement);
            idx = pos + replacement.len();
        } else {
            idx = pos + prefix.len();
        }
    }
    input
}

fn replace_frac(mut input: String) -> String {
    const CMD: &str = r"\frac";
    let mut idx = 0;
    while let Some(rel) = input[idx..].find(CMD) {
        let pos = idx + rel;
        if let Some((num, after_num)) = read_balanced_braces(&input, pos + CMD.len()) {
            if let Some((den, after_den)) = read_balanced_braces(&input, after_num) {
                let replacement = format!(
                    "({} / {})",
                    format_formula(&num, false),
                    format_formula(&den, false)
                );
                input.replace_range(pos..after_den, &replacement);
                idx = pos + replacement.len();
                continue;
            }
        }
        idx = pos + CMD.len();
    }
    input
}

fn replace_sqrt(mut input: String) -> String {
    const CMD: &str = r"\sqrt";
    let mut idx = 0;
    while let Some(rel) = input[idx..].find(CMD) {
        let pos = idx + rel;
        let mut brace_pos = pos + CMD.len();
        if input[brace_pos..].starts_with('[') {
            if let Some(close) = input[brace_pos + 1..].find(']') {
                brace_pos = brace_pos + 1 + close + 1;
            }
        }
        if let Some((inner, end_idx)) = read_balanced_braces(&input, brace_pos) {
            let replacement = format!("√({})", format_formula(&inner, false));
            input.replace_range(pos..end_idx, &replacement);
            idx = pos + replacement.len();
        } else {
            idx = pos + CMD.len();
        }
    }
    input
}

pub fn format_formula(latex: &str, use_markdown_emphasis: bool) -> String {
    if latex.trim().is_empty() {
        return String::new();
    }

    let mut result = latex.trim().to_string();
    result = replace_single_arg_command(result, r"\text", |s| s.to_string());
    result = replace_single_arg_command(result, r"\mathrm", |s| s.to_string());
    result = replace_single_arg_command(result, r"\mathbf", |s| {
        if use_markdown_emphasis {
            format!("**{s}**")
        } else {
            s.to_string()
        }
    });
    result = replace_single_arg_command(result, r"\mathit", |s| {
        if use_markdown_emphasis {
            format!("*{s}*")
        } else {
            s.to_string()
        }
    });

    result = replace_frac(result);
    result = replace_sqrt(result);

    for (cmd, sym) in MATH_SYMBOLS.iter() {
        result = result.replace(cmd, sym);
    }

    result = SUP_BRACED_RE
        .replace_all(&result, |caps: &regex::Captures| to_superscript(&caps[1]))
        .into_owned();
    result = SUB_BRACED_RE
        .replace_all(&result, |caps: &regex::Captures| to_subscript(&caps[1]))
        .into_owned();
    result = SUP_SINGLE_RE
        .replace_all(&result, |caps: &regex::Captures| to_superscript(&caps[1]))
        .into_owned();
    result = SUB_SINGLE_RE
        .replace_all(&result, |caps: &regex::Captures| to_subscript(&caps[1]))
        .into_owned();

    result = result.replace('{', "").replace('}', "");
    result = MULTI_SPACE_RE.replace_all(&result, " ").into_owned();
    result.trim().to_string()
}

pub fn replace_inline_and_display_math(text: &str, use_markdown_emphasis: bool) -> String {
    if !text.contains('$') {
        return text.to_string();
    }

    let after_display = DISPLAY_MATH_RE
        .replace_all(text, |caps: &regex::Captures| {
            format_formula(&caps[1], use_markdown_emphasis)
        })
        .into_owned();

    // Pandoc/GFM-style inline math scanner (protects "$50 and $20")
    let chars: Vec<(usize, char)> = after_display.char_indices().collect();
    let mut out = String::with_capacity(after_display.len());
    let mut i = 0;
    while i < chars.len() {
        let (byte_idx, ch) = chars[i];
        if ch == '$' {
            let prev_ok = if i == 0 {
                true
            } else {
                let p = chars[i - 1].1;
                p != '\\' && p != '$' && !p.is_alphanumeric() && p != '_'
            };
            let next_ok = i + 1 < chars.len()
                && chars[i + 1].1 != '$'
                && !chars[i + 1].1.is_whitespace();

            if prev_ok && next_ok {
                let mut found_end = None;
                let mut j = i + 1;
                while j < chars.len() {
                    let cj = chars[j].1;
                    if cj == '\n' || cj == '\r' {
                        break;
                    }
                    if cj == '$' {
                        let before_close = chars[j - 1].1;
                        let after_close_ok = if j + 1 >= chars.len() {
                            true
                        } else {
                            let ac = chars[j + 1].1;
                            ac != '$' && !ac.is_alphanumeric() && ac != '_'
                        };
                        if before_close != '\\' && !before_close.is_whitespace() && after_close_ok {
                            found_end = Some(j);
                        }
                        break;
                    }
                    j += 1;
                }

                if let Some(end_j) = found_end {
                    let start_inner = chars[i + 1].0;
                    let end_inner = chars[end_j].0;
                    let formula = &after_display[start_inner..end_inner];
                    out.push_str(&format_formula(formula, use_markdown_emphasis));
                    i = end_j + 1;
                    continue;
                }
            }
        }
        out.push(ch);
        let _ = byte_idx;
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_formula_handles_nested_braces() {
        let formatted = format_formula(r"\frac{x^{2} + 1}{\sqrt{\alpha + \beta}}", false);
        assert_eq!("(x² + 1 / √(α + β))", formatted);
    }

    #[test]
    fn replace_inline_and_display_math_preserves_currency() {
        let input = r"The textbook costs $50 and saves $20, while $x_i + y^2 = \alpha$ holds and $1 + 2 = 3$.";
        let output = replace_inline_and_display_math(input, false);
        assert!(output.contains("$50 and saves $20"), "got: {output}");
        assert!(output.contains("xᵢ + y² = α"), "got: {output}");
        assert!(output.contains("1 + 2 = 3"), "got: {output}");
    }
}
