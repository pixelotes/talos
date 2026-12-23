//! Reading a page down to its main content, by text density.
//!
//! A small, dependency-free version of the Readability idea: parse the
//! HTML into a light DOM, score every paragraph-like block by how much
//! prose it holds (length, commas, sentence ends) discounted by how much
//! of it is links, credit that score to its parent and half to its
//! grandparent, and take the best-scoring container — with its qualifying
//! siblings — as the article. Menus, headers and footers are mostly links
//! and short fragments, so they score badly and stay out; semantic
//! boilerplate (`nav`, `header`, `footer`, `aside`, forms) and hidden or
//! negatively-named blocks (`sidebar`, `cookie`, `share`, …) never count.
//!
//! It is a heuristic, not a browser: no JavaScript runs, no CSS cascade
//! beyond `display:none`, and a page that is only a menu extracts to
//! nothing, which the handler reports instead of inventing a summary.
//! Everything is bounded: the fetch already caps a body at a megabyte,
//! and the parser gives up past [`MAX_NODES`] elements.

/// The most elements the parser will build before giving up.
const MAX_NODES: usize = 60_000;
/// The least extracted prose worth summarising, in characters.
const MIN_CHARS: usize = 200;

/// What a page read down to: its title, when it has one, and its content
/// as `(heading, text)` sections in document order. The first section's
/// heading is the title or empty; later headings are the page's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Extracted {
    /// The page title (`<title>`, else the first `<h1>`), cleaned.
    pub(crate) title: Option<String>,
    /// Heading and prose per section; never empty when returned.
    pub(crate) sections: Vec<(String, String)>,
}

impl Extracted {
    /// All the prose, sections joined, for length checks.
    pub(crate) fn chars(&self) -> usize {
        self.sections.iter().map(|(_, text)| text.chars().count()).sum()
    }
}

/// One element of the light DOM. Text sits between elements as children,
/// so document order survives.
struct Node {
    tag: String,
    parent: Option<usize>,
    children: Vec<Child>,
    /// `class` and `id` together, lower-cased, for the name heuristics.
    names: String,
    hidden: bool,
}

enum Child {
    Text(String),
    Element(usize),
}

/// Per-element prose measures, computed bottom-up.
#[derive(Clone, Copy, Default)]
struct Metrics {
    /// Characters of text below, whitespace collapsed.
    text: usize,
    /// Of those, characters inside links.
    link: usize,
    commas: usize,
    sentence_ends: usize,
}

impl Metrics {
    fn link_density(self) -> f64 {
        if self.text == 0 {
            1.0
        } else {
            ratio(self.link, self.text)
        }
    }
}

/// Extracts the main content of an HTML page, or `None` when there is no
/// prose worth summarising in it.
pub(crate) fn extract(html: &str) -> Option<Extracted> {
    let nodes = parse(html)?;
    let metrics = measure(&nodes);
    let title = page_title(&nodes);
    let roots = content_roots(&nodes, &metrics);
    let mut sections = sections_of(&nodes, &roots, title.as_deref());
    if sections.iter().map(|(_, text)| text.chars().count()).sum::<usize>() < MIN_CHARS {
        // No container scored: read the body with the boilerplate cut out,
        // which is right for a plain page with no article markup.
        let body = nodes
            .iter()
            .position(|node| node.tag == "body")
            .unwrap_or(0);
        sections = sections_of(&nodes, &[body], title.as_deref());
    }
    if sections.iter().map(|(_, text)| text.chars().count()).sum::<usize>() < MIN_CHARS {
        return None;
    }
    if let Some(title) = &title
        && let Some(first) = sections.first_mut()
        && first.0.is_empty()
    {
        first.0.clone_from(title);
    }
    Some(Extracted { title, sections })
}

/// The containers that hold the article: the best-scoring one, plus
/// siblings that score well enough to be part of the same piece (an
/// article split across sibling `div`s). Empty when nothing scores.
fn content_roots(nodes: &[Node], metrics: &[Metrics]) -> Vec<usize> {
    let mut scores = vec![0.0_f64; nodes.len()];
    for (index, node) in nodes.iter().enumerate() {
        if !is_prose_block(node) || metrics[index].text < 25 {
            continue;
        }
        if metrics[index].link_density() > 0.5 || in_boilerplate(nodes, index) {
            continue;
        }
        if node.tag == "li" && (metrics[index].text < 80 || metrics[index].link_density() > 0.35) {
            continue;
        }
        let score = 1.0
            + count(metrics[index].commas.min(10))
            + (count(metrics[index].text) / 100.0).min(3.0)
            + count(metrics[index].sentence_ends.min(5)) * 0.5;
        if let Some(parent) = node.parent {
            scores[parent] += score;
            if let Some(grandparent) = nodes[parent].parent {
                scores[grandparent] += score / 2.0;
            }
        }
    }
    let final_score = |index: usize| -> f64 {
        let node = &nodes[index];
        let mut score = scores[index] + name_bonus(node);
        match node.tag.as_str() {
            "article" | "main" => score += 5.0,
            "section" => score += 2.0,
            _ => {}
        }
        score * (1.0 - metrics[index].link_density())
    };
    let eligible = |index: usize| -> bool {
        let node = &nodes[index];
        matches!(node.tag.as_str(), "article" | "main" | "section" | "div" | "body")
            && !node.hidden
            && !is_boilerplate_tag(&node.tag)
            && !in_boilerplate(nodes, index)
            && metrics[index].text >= MIN_CHARS
    };
    let Some(best) = (0..nodes.len())
        .filter(|&index| eligible(index))
        .max_by(|&a, &b| final_score(a).total_cmp(&final_score(b)))
    else {
        return Vec::new();
    };
    if final_score(best) < 5.0 {
        return Vec::new();
    }
    let threshold = (final_score(best) * 0.25).max(8.0);
    let mut roots = vec![best];
    if let Some(parent) = nodes[best].parent {
        for child in &nodes[parent].children {
            let Child::Element(sibling) = child else {
                continue;
            };
            let sibling = *sibling;
            if sibling == best || nodes[sibling].hidden || in_boilerplate(nodes, sibling) {
                continue;
            }
            let qualifies = (eligible(sibling)
                && final_score(sibling) >= threshold
                && metrics[sibling].link_density() < 0.35
                && name_bonus(&nodes[sibling]) >= 0.0)
                || (nodes[sibling].tag == "p"
                    && metrics[sibling].text >= 80
                    && metrics[sibling].link_density() < 0.25);
            if qualifies {
                roots.push(sibling);
            }
        }
        roots.sort_unstable();
    }
    roots
}

/// Paragraph-like blocks whose prose votes for their container.
fn is_prose_block(node: &Node) -> bool {
    !node.hidden
        && matches!(
            node.tag.as_str(),
            "p" | "pre" | "blockquote" | "td" | "li" | "h2" | "h3" | "h4"
        )
        && name_bonus(node) >= 0.0
}

/// The class/id heuristic: names that say article, names that say chrome.
fn name_bonus(node: &Node) -> f64 {
    const POSITIVE: [&str; 12] = [
        "article", "content", "post", "entry", "text", "body", "main", "story", "prose",
        "markdown", "detail", "description",
    ];
    const NEGATIVE: [&str; 24] = [
        "nav", "menu", "header", "footer", "sidebar", "comment", "promo", "advert", "cookie",
        "popup", "modal", "share", "social", "related", "breadcrumb", "pagination", "banner",
        "newsletter", "signup", "login", "toolbar", "widget", "sponsor", "ad",
    ];
    let mut bonus = 0.0;
    for word in node.names.split(|c: char| !c.is_ascii_alphanumeric()) {
        if POSITIVE.contains(&word) {
            bonus += 5.0;
        } else if NEGATIVE.contains(&word) {
            bonus -= 8.0;
        }
    }
    bonus
}

/// Tags that are page chrome, not content, wherever they appear.
fn is_boilerplate_tag(tag: &str) -> bool {
    matches!(
        tag,
        "nav" | "header" | "footer" | "aside" | "form" | "button" | "select" | "textarea"
            | "input" | "script" | "style" | "noscript" | "template" | "iframe" | "object"
            | "embed" | "svg" | "canvas" | "head" | "title"
    )
}

/// Whether an element sits inside page chrome (itself included).
fn in_boilerplate(nodes: &[Node], mut index: usize) -> bool {
    loop {
        let node = &nodes[index];
        if is_boilerplate_tag(&node.tag) || node.hidden {
            return true;
        }
        match node.parent {
            Some(parent) => index = parent,
            None => return false,
        }
    }
}

/// The prose under the roots, split into sections at headings.
fn sections_of(nodes: &[Node], roots: &[usize], title: Option<&str>) -> Vec<(String, String)> {
    let mut sections: Vec<(String, String)> = vec![(String::new(), String::new())];
    for &root in roots {
        walk_text(nodes, root, title, &mut sections);
    }
    sections
        .into_iter()
        .map(|(heading, text)| (heading, clean_lines(&text)))
        .filter(|(_, text)| !text.is_empty())
        .collect()
}

/// Walks one root in document order, appending prose to the sections and
/// opening a new one at each heading. Iterative: page depth is not ours
/// to trust.
fn walk_text(
    nodes: &[Node],
    root: usize,
    title: Option<&str>,
    sections: &mut Vec<(String, String)>,
) {
    enum Step {
        Enter(usize),
        Exit(usize),
    }
    let mut stack = vec![Step::Enter(root)];
    while let Some(step) = stack.pop() {
        match step {
            Step::Enter(index) => {
                let node = &nodes[index];
                if index != root
                    && (node.hidden
                        || is_boilerplate_tag(&node.tag)
                        || (name_bonus(node) < 0.0
                            && matches!(node.tag.as_str(), "div" | "section" | "ul" | "ol")))
                {
                    continue;
                }
                if matches!(node.tag.as_str(), "h1" | "h2" | "h3") && index != root {
                    let heading = clean_lines(&node_text(nodes, index));
                    if !heading.is_empty() && Some(heading.as_str()) != title {
                        sections.push((heading, String::new()));
                    }
                    continue;
                }
                if is_block(&node.tag) {
                    push_break(sections);
                }
                stack.push(Step::Exit(index));
                for child in node.children.iter().rev() {
                    match child {
                        Child::Text(text) => {
                            if let Some((_, current)) = sections.last_mut() {
                                current.push_str(text);
                                current.push(' ');
                            }
                        }
                        Child::Element(child) => stack.push(Step::Enter(*child)),
                    }
                }
            }
            Step::Exit(index) => {
                if is_block(&nodes[index].tag) {
                    push_break(sections);
                }
            }
        }
    }
}

fn push_break(sections: &mut [(String, String)]) {
    if let Some((_, current)) = sections.last_mut()
        && !current.ends_with('\n')
    {
        current.push('\n');
    }
}

/// Tags that break a line of prose.
fn is_block(tag: &str) -> bool {
    matches!(
        tag,
        "p" | "div" | "section" | "article" | "main" | "li" | "ul" | "ol" | "blockquote" | "pre"
            | "table" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "br" | "hr" | "figure"
            | "figcaption" | "dl" | "dt" | "dd"
    )
}

/// All the text under an element, whitespace collapsed.
fn node_text(nodes: &[Node], root: usize) -> String {
    let mut out = String::new();
    let mut stack = vec![root];
    while let Some(index) = stack.pop() {
        let node = &nodes[index];
        if node.hidden || is_boilerplate_tag(&node.tag) {
            continue;
        }
        for child in node.children.iter().rev() {
            match child {
                Child::Text(text) => {
                    out.push_str(text);
                    out.push(' ');
                }
                Child::Element(child) => stack.push(*child),
            }
        }
    }
    out
}

/// The page title: `<title>`, else the first `<h1>`.
fn page_title(nodes: &[Node]) -> Option<String> {
    for wanted in ["title", "h1"] {
        if let Some(node) = nodes.iter().position(|node| node.tag == wanted) {
            let text = clean_lines(&node_text(nodes, node));
            let text = text.replace('\n', " ");
            if !text.is_empty() {
                return Some(text);
            }
        }
    }
    None
}

/// Lines trimmed, inner whitespace collapsed, duplicates and fragments
/// dropped.
fn clean_lines(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.chars().count() < 3 || lines.last() == Some(&line) {
            continue;
        }
        lines.push(line);
    }
    lines.join("\n")
}

/// Bottom-up prose measures. Children always have higher indexes than
/// their parent (the parser builds in document order), so one reverse
/// pass suffices.
fn measure(nodes: &[Node]) -> Vec<Metrics> {
    let mut metrics = vec![Metrics::default(); nodes.len()];
    for index in (0..nodes.len()).rev() {
        let node = &nodes[index];
        if node.hidden || matches!(node.tag.as_str(), "script" | "style" | "noscript" | "template")
        {
            continue;
        }
        let mut own = Metrics::default();
        for child in &node.children {
            match child {
                Child::Text(text) => {
                    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    own.text += collapsed.chars().count();
                    own.commas += collapsed.matches(',').count();
                    own.sentence_ends += collapsed
                        .chars()
                        .filter(|c| matches!(c, '.' | '!' | '?' | '…'))
                        .count();
                }
                Child::Element(child) => {
                    let child_metrics = metrics[*child];
                    own.text += child_metrics.text;
                    own.link += child_metrics.link;
                    own.commas += child_metrics.commas;
                    own.sentence_ends += child_metrics.sentence_ends;
                }
            }
        }
        if node.tag == "a" {
            own.link = own.text;
        }
        metrics[index] = own;
    }
    metrics
}

/// A count as a float, saturating rather than wrapping.
fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

fn ratio(part: usize, whole: usize) -> f64 {
    count(part) / count(whole)
}

/// Parses HTML into the light DOM, or `None` past [`MAX_NODES`].
///
/// Forgiving the way browsers are, in the small: unclosed tags close with
/// their parent, a block closes an open `p`, `li` closes `li`, raw-text
/// elements (`script`, `style`) are read to their close tag and dropped.
fn parse(html: &str) -> Option<Vec<Node>> {
    let mut nodes = vec![Node {
        tag: "#root".to_owned(),
        parent: None,
        children: Vec::new(),
        names: String::new(),
        hidden: false,
    }];
    let mut stack: Vec<usize> = vec![0];
    let bytes = html.as_bytes();
    let mut pos = 0;
    while pos < bytes.len() {
        if bytes[pos] != b'<' {
            let end = html[pos..].find('<').map_or(html.len(), |at| pos + at);
            push_text(&mut nodes, &stack, &html[pos..end]);
            pos = end;
            continue;
        }
        let Some(close) = html[pos..].find('>') else {
            break;
        };
        let inside = &html[pos + 1..pos + close];
        pos += close + 1;
        if inside.starts_with('!') || inside.starts_with('?') {
            // Comments, doctype, processing instructions. A comment may
            // contain `>`; its real end is `-->`.
            if inside.starts_with("!--")
                && !inside.ends_with("--")
                && let Some(end) = html[pos..].find("-->")
            {
                pos += end + 3;
            }
            continue;
        }
        if let Some(name) = inside.strip_prefix('/') {
            let name = name.trim().to_ascii_lowercase();
            if let Some(at) = stack.iter().rposition(|&index| nodes[index].tag == name) {
                stack.truncate(at);
            }
            continue;
        }
        let self_closing = inside.ends_with('/');
        let inside = inside.trim_end_matches('/');
        let (name, attrs) = match inside.find(|c: char| c.is_ascii_whitespace()) {
            Some(at) => (&inside[..at], &inside[at..]),
            None => (inside, ""),
        };
        let tag = name.trim().to_ascii_lowercase();
        if tag.is_empty() || !tag.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        if nodes.len() >= MAX_NODES {
            return None;
        }
        close_implicit(&nodes, &mut stack, &tag);
        let parent = *stack.last().unwrap_or(&0);
        let index = nodes.len();
        nodes.push(Node {
            tag: tag.clone(),
            parent: Some(parent),
            children: Vec::new(),
            names: attribute_names(attrs),
            hidden: is_hidden(attrs),
        });
        nodes[parent].children.push(Child::Element(index));
        if is_void(&tag) || self_closing {
            continue;
        }
        if matches!(tag.as_str(), "script" | "style" | "textarea") {
            pos = skip_raw_text(html, pos, &tag);
            continue;
        }
        if tag == "title" {
            let end = find_close(html, pos, "title").unwrap_or(html.len());
            let text = decode_entities(&html[pos..end]);
            nodes[index].children.push(Child::Text(text));
            pos = end;
            continue;
        }
        stack.push(index);
    }
    Some(nodes)
}

fn push_text(nodes: &mut [Node], stack: &[usize], raw: &str) {
    if raw.trim().is_empty() {
        return;
    }
    let parent = *stack.last().unwrap_or(&0);
    let text = decode_entities(raw);
    nodes[parent].children.push(Child::Text(text));
}

/// The small set of implicit closes that matters for prose structure.
fn close_implicit(nodes: &[Node], stack: &mut Vec<usize>, opening: &str) {
    let closes = |open: &str| -> bool {
        match opening {
            "li" => open == "li" || open == "p",
            "td" | "th" => matches!(open, "td" | "th" | "p"),
            "tr" => matches!(open, "tr" | "td" | "th" | "p"),
            "option" => open == "option",
            _ => open == "p" && is_block(opening),
        }
    };
    while stack.len() > 1 {
        let top = *stack.last().unwrap_or(&0);
        if closes(&nodes[top].tag) {
            stack.pop();
        } else {
            break;
        }
    }
}

fn is_void(tag: &str) -> bool {
    matches!(
        tag,
        "area" | "base" | "br" | "col" | "embed" | "hr" | "img" | "input" | "link" | "meta"
            | "param" | "source" | "track" | "wbr"
    )
}

/// Where the close tag of a raw-text element starts, case-insensitively.
fn find_close(html: &str, from: usize, tag: &str) -> Option<usize> {
    let haystack = html[from..].to_ascii_lowercase();
    haystack.find(&format!("</{tag}")).map(|at| from + at)
}

fn skip_raw_text(html: &str, from: usize, tag: &str) -> usize {
    match find_close(html, from, tag) {
        Some(at) => html[at..].find('>').map_or(html.len(), |end| at + end + 1),
        None => html.len(),
    }
}

/// `class` and `id` values together, lower-cased.
fn attribute_names(attrs: &str) -> String {
    let mut names = String::new();
    for wanted in ["class", "id"] {
        if let Some(value) = attribute(attrs, wanted) {
            names.push(' ');
            names.push_str(&value.to_ascii_lowercase());
        }
    }
    names
}

fn is_hidden(attrs: &str) -> bool {
    if attribute(attrs, "hidden").is_some() || has_bare_attribute(attrs, "hidden") {
        return true;
    }
    if attribute(attrs, "aria-hidden").is_some_and(|value| value.eq_ignore_ascii_case("true")) {
        return true;
    }
    if attribute(attrs, "type").is_some_and(|value| value.eq_ignore_ascii_case("hidden")) {
        return true;
    }
    attribute(attrs, "style").is_some_and(|style| {
        let style: String = style
            .chars()
            .filter(|c| !c.is_ascii_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();
        style.contains("display:none") || style.contains("visibility:hidden")
    })
}

fn has_bare_attribute(attrs: &str, wanted: &str) -> bool {
    attrs
        .split(|c: char| c.is_ascii_whitespace() || c == '/')
        .any(|word| word.eq_ignore_ascii_case(wanted))
}

/// One attribute's value, quoted or bare. Deliberately small: attribute
/// values containing `>` already ended the tag scan, as they would in
/// any scanner this size; the density score tolerates the damage.
fn attribute(attrs: &str, wanted: &str) -> Option<String> {
    let lower = attrs.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find(wanted) {
        let start = from + at;
        let before_ok = start == 0
            || !lower.as_bytes()[start - 1].is_ascii_alphanumeric()
                && lower.as_bytes()[start - 1] != b'-';
        let rest = &attrs[start + wanted.len()..];
        let rest = rest.trim_start();
        if before_ok && let Some(value) = rest.strip_prefix('=') {
            let value = value.trim_start();
            if let Some(quoted) = value.strip_prefix('"') {
                return quoted.split('"').next().map(str::to_owned);
            }
            if let Some(quoted) = value.strip_prefix('\'') {
                return quoted.split('\'').next().map(str::to_owned);
            }
            return value
                .split(|c: char| c.is_ascii_whitespace())
                .next()
                .map(str::to_owned);
        }
        from = start + wanted.len();
    }
    None
}

/// HTML entities: the named few prose uses, and numeric references.
fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at + 1..];
        let Some(end) = tail.find(';').filter(|&end| end <= 10) else {
            out.push('&');
            rest = tail;
            continue;
        };
        let entity = &tail[..end];
        if let Some(decoded) = entity_char(entity) {
            out.push(decoded);
        } else {
            out.push('&');
            out.push_str(entity);
            out.push(';');
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

fn entity_char(entity: &str) -> Option<char> {
    if let Some(number) = entity.strip_prefix('#') {
        let value = if let Some(hex) = number.strip_prefix(['x', 'X']) {
            u32::from_str_radix(hex, 16).ok()?
        } else {
            number.parse().ok()?
        };
        return char::from_u32(value);
    }
    Some(match entity {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "copy" => '©',
        "reg" => '®',
        "hellip" => '…',
        "mdash" => '—',
        "ndash" => '–',
        "laquo" => '«',
        "raquo" => '»',
        "iexcl" => '¡',
        "iquest" => '¿',
        "aacute" => 'á',
        "eacute" => 'é',
        "iacute" => 'í',
        "oacute" => 'ó',
        "uacute" => 'ú',
        "Aacute" => 'Á',
        "Eacute" => 'É',
        "Iacute" => 'Í',
        "Oacute" => 'Ó',
        "Uacute" => 'Ú',
        "ntilde" => 'ñ',
        "Ntilde" => 'Ñ',
        "uuml" => 'ü',
        "ccedil" => 'ç',
        "euro" => '€',
        "pound" => '£',
        "deg" => '°',
        "middot" => '·',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::extract;

    const PAGE: &str = "<!doctype html><html><head><title>La cosecha de 2026</title>\
        <style>.menu{color:red}</style></head><body>\
        <header><nav><ul><li><a href='/'>Inicio</a></li><li><a href='/noticias'>Noticias</a></li>\
        <li><a href='/deportes'>Deportes</a></li><li><a href='/economia'>Economía</a></li></ul></nav></header>\
        <div class='sidebar'><h2>Lo más leído</h2><ul>\
        <li><a href='/a'>El tren llega tarde otra vez a la estación</a></li>\
        <li><a href='/b'>El mercado abre con subidas del dos por ciento</a></li></ul></div>\
        <article class='article-content'><h1>La cosecha de 2026</h1>\
        <p>La cosecha de naranjas de Valencia alcanzó 1,2 millones de toneladas en 2026, \
        un 14 por ciento más que el año anterior, según la conselleria de Agricultura.</p>\
        <p>Los agricultores de la Ribera atribuyen el aumento a las lluvias de marzo, \
        que llenaron los embalses hasta el 78 por ciento de su capacidad total.</p>\
        <h2>Precios</h2>\
        <p>El precio en origen subió a 0,42 euros por kilo, y las cooperativas de Alzira \
        contrataron a 300 personas más para la campaña de recogida de diciembre.</p>\
        <div class='share-buttons'><a href='/comparte'>Comparte esta noticia con tus amigos</a></div>\
        </article>\
        <footer><p>© 2026 Diario Ejemplo. Todos los derechos reservados. \
        <a href='/legal'>Aviso legal</a> <a href='/privacidad'>Privacidad</a></p></footer>\
        <script>var menu = 'no es contenido';</script></body></html>";

    #[test]
    fn the_article_wins_over_menu_sidebar_and_footer() {
        let extracted = extract(PAGE).expect("the article extracts");
        assert_eq!(extracted.title.as_deref(), Some("La cosecha de 2026"));
        let text: String = extracted
            .sections
            .iter()
            .map(|(_, text)| text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("1,2 millones de toneladas"), "{text}");
        assert!(text.contains("0,42 euros por kilo"), "{text}");
        for chrome in ["Inicio", "Lo más leído", "Aviso legal", "Comparte", "no es contenido"] {
            assert!(!text.contains(chrome), "{chrome} leaked into: {text}");
        }
        assert!(
            extracted.sections.iter().any(|(heading, _)| heading == "Precios"),
            "{:?}",
            extracted.sections
        );
    }

    #[test]
    fn a_menu_only_page_extracts_to_nothing() {
        let page = "<html><body><nav><ul><li><a href='/'>Inicio</a></li>\
            <li><a href='/x'>Sección</a></li></ul></nav>\
            <div id='app'></div><script>render()</script></body></html>";
        assert_eq!(extract(page), None);
    }

    #[test]
    fn a_plain_page_without_article_markup_still_reads() {
        let page = "<html><body><h1>Notas del huerto</h1>\
            <p>Este año plantamos 40 tomateras en abril, y la cosecha de agosto \
            superó los 90 kilos entre todas las filas del bancal de abajo.</p>\
            <p>El riego por goteo gastó 2.000 litros en julio, la mitad que el \
            verano pasado, cuando regábamos a manta cada tres días seguidos.</p>\
            </body></html>";
        let extracted = extract(page).expect("plain prose extracts");
        assert!(extracted.chars() >= 200);
    }

    #[test]
    fn entities_and_hidden_blocks() {
        let page = "<html><body><article>\
            <p>El ni&ntilde;o de Mar&iacute;a cumpli&oacute; 9 a&ntilde;os en 2026 y lo celebraron \
            en el parque de Benimaclet con 30 amigos de su clase de cuarto.</p>\
            <p style='display:none'>Este párrafo oculto habla de 999 secretos que \
            nadie debería leer en el resumen de la página publicada.</p>\
            <p>La fiesta terminó a las ocho de la tarde, cuando el ayuntamiento \
            apagó las luces del parque y cada familia volvió a su casa.</p>\
            </article></body></html>";
        let extracted = extract(page).expect("extracts");
        let text = &extracted.sections[0].1;
        assert!(text.contains("niño de María"), "{text}");
        assert!(!text.contains("999 secretos"), "{text}");
    }
}
