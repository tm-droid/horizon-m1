//! A small backtracking regex engine for `String.matches/split/replaceAll`. Unsupported syntax throws
//! UnsupportedOperationException naming the feature.
use super::*;

#[derive(Clone)]
enum Item {
    Range(char, char),
    Digit(bool),
    Space(bool),
    Word(bool),
}

impl Item {
    fn has(&self, c: char) -> bool {
        match self {
            Item::Range(a, b) => *a <= c && c <= *b,
            Item::Digit(n) => c.is_ascii_digit() != *n,
            Item::Space(n) => matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r') != *n,
            Item::Word(n) => (c.is_ascii_alphanumeric() || c == '_') != *n,
        }
    }
}

enum Node {
    Char(char),
    Any,
    Class(Vec<Item>, bool),
    Group(Vec<Vec<Node>>),
    Repeat(Box<Node>, usize, usize, bool),
    Start,
    End,
}

fn unsupported(f: &str) -> Throw {
    uoe(&format!("regex feature not supported: {f}"))
}

struct Parser {
    c: Vec<char>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }
    fn alt(&mut self) -> Result<Vec<Vec<Node>>, Throw> {
        let mut alts = vec![self.seq()?];
        while self.peek() == Some('|') {
            self.i += 1;
            alts.push(self.seq()?);
        }
        Ok(alts)
    }
    fn seq(&mut self) -> Result<Vec<Node>, Throw> {
        let mut out = vec![];
        while let Some(ch) = self.peek() {
            if ch == '|' || ch == ')' {
                break;
            }
            let atom = self.atom()?;
            out.push(self.quant(atom)?);
        }
        Ok(out)
    }
    fn quant(&mut self, atom: Node) -> Result<Node, Throw> {
        let (min, max) = match self.peek() {
            Some('?') => (0, 1),
            Some('*') => (0, usize::MAX),
            Some('+') => (1, usize::MAX),
            Some('{') => {
                let close = self.c[self.i..].iter().position(|c| *c == '}').ok_or_else(|| iae("Unclosed counted closure"))?;
                let body: String = self.c[self.i + 1..self.i + close].iter().collect();
                self.i += close;
                let num = |s: &str| s.parse::<usize>().map_err(|_| iae("Illegal repetition"));
                match body.split_once(',') {
                    None => (num(&body)?, num(&body)?),
                    Some((a, "")) => (num(a)?, usize::MAX),
                    Some((a, b)) => (num(a)?, num(b)?),
                }
            }
            _ => return Ok(atom),
        };
        self.i += 1;
        let greedy = match self.peek() {
            Some('?') => {
                self.i += 1;
                false
            }
            Some('+') => return Err(unsupported("possessive quantifier")),
            _ => true,
        };
        Ok(Node::Repeat(Box::new(atom), min, max, greedy))
    }
    fn atom(&mut self) -> Result<Node, Throw> {
        let c = self.peek().unwrap_or('\0');
        self.i += 1;
        Ok(match c {
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '(' => {
                if self.peek() == Some('?') {
                    if self.c.get(self.i + 1) == Some(&':') {
                        self.i += 2;
                    } else {
                        return Err(unsupported("group modifier or lookaround (?"));
                    }
                }
                let a = self.alt()?;
                if self.peek() != Some(')') {
                    return Err(iae("Unclosed group"));
                }
                self.i += 1;
                Node::Group(a)
            }
            '[' => self.class()?,
            '\\' => {
                let e = self.peek().ok_or_else(|| iae("Unexpected internal error"))?;
                self.i += 1;
                match e {
                    'd' => Node::Class(vec![Item::Digit(false)], false),
                    'D' => Node::Class(vec![Item::Digit(true)], false),
                    's' => Node::Class(vec![Item::Space(false)], false),
                    'S' => Node::Class(vec![Item::Space(true)], false),
                    'w' => Node::Class(vec![Item::Word(false)], false),
                    'W' => Node::Class(vec![Item::Word(true)], false),
                    't' => Node::Char('\t'),
                    'n' => Node::Char('\n'),
                    'r' => Node::Char('\r'),
                    'f' => Node::Char('\u{c}'),
                    '1'..='9' => return Err(unsupported("back reference")),
                    x if x.is_alphanumeric() => return Err(unsupported(&format!("escape \\{x}"))),
                    x => Node::Char(x),
                }
            }
            '*' | '+' | '?' => return Err(iae("Dangling meta character")),
            x => Node::Char(x),
        })
    }
    fn class(&mut self) -> Result<Node, Throw> {
        let neg = if self.peek() == Some('^') {
            self.i += 1;
            true
        } else {
            false
        };
        let mut items = vec![];
        loop {
            let c = self.peek().ok_or_else(|| iae("Unclosed character class"))?;
            self.i += 1;
            match c {
                ']' => break,
                '[' => return Err(unsupported("nested character class")),
                '&' if self.peek() == Some('&') => return Err(unsupported("character class intersection &&")),
                _ => {
                    let lo = if c == '\\' {
                        let e = self.peek().ok_or_else(|| iae("Unexpected internal error"))?;
                        self.i += 1;
                        match e {
                            'd' => { items.push(Item::Digit(false)); continue; }
                            'D' => { items.push(Item::Digit(true)); continue; }
                            's' => { items.push(Item::Space(false)); continue; }
                            'S' => { items.push(Item::Space(true)); continue; }
                            'w' => { items.push(Item::Word(false)); continue; }
                            'W' => { items.push(Item::Word(true)); continue; }
                            't' => '\t',
                            'n' => '\n',
                            'r' => '\r',
                            'f' => '\u{c}',
                            x if x.is_alphanumeric() => return Err(unsupported(&format!("escape \\{x} in class"))),
                            x => x,
                        }
                    } else {
                        c
                    };
                    if self.peek() == Some('-') && self.c.get(self.i + 1).is_some_and(|n| *n != ']') {
                        self.i += 1;
                        let mut hi = self.peek().unwrap_or(lo);
                        self.i += 1;
                        if hi == '\\' {
                            hi = self.peek().ok_or_else(|| iae("Unexpected internal error"))?;
                            self.i += 1;
                        }
                        if hi < lo {
                            return Err(iae("Illegal character range"));
                        }
                        items.push(Item::Range(lo, hi));
                    } else {
                        items.push(Item::Range(lo, lo));
                    }
                }
            }
        }
        Ok(Node::Class(items, neg))
    }
}

type K<'a> = &'a mut dyn FnMut(usize) -> bool;

fn m_seq(nodes: &[Node], t: &[char], pos: usize, k: K) -> bool {
    match nodes.split_first() {
        None => k(pos),
        Some((n, rest)) => m_node(n, t, pos, &mut |p| m_seq(rest, t, p, &mut *k)),
    }
}

fn m_node(n: &Node, t: &[char], pos: usize, k: K) -> bool {
    match n {
        Node::Char(c) => pos < t.len() && t[pos] == *c && k(pos + 1),
        Node::Any => pos < t.len() && !matches!(t[pos], '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}') && k(pos + 1),
        Node::Class(items, neg) => pos < t.len() && (items.iter().any(|i| i.has(t[pos])) != *neg) && k(pos + 1),
        Node::Start => pos == 0 && k(pos),
        Node::End => pos == t.len() && k(pos),
        Node::Group(alts) => alts.iter().any(|a| m_seq(a, t, pos, &mut *k)),
        Node::Repeat(inner, min, max, greedy) => m_rep(inner, *min, *max, *greedy, 0, t, pos, k),
    }
}

#[allow(clippy::too_many_arguments)]
fn m_rep(n: &Node, min: usize, max: usize, greedy: bool, count: usize, t: &[char], pos: usize, k: K) -> bool {
    if count < min {
        return m_node(n, t, pos, &mut |p| m_rep(n, min, max, greedy, count + 1, t, p, &mut *k));
    }
    if greedy {
        if count < max && m_node(n, t, pos, &mut |p| p != pos && m_rep(n, min, max, greedy, count + 1, t, p, &mut *k)) {
            return true;
        }
        k(pos)
    } else {
        if k(pos) {
            return true;
        }
        count < max && m_node(n, t, pos, &mut |p| p != pos && m_rep(n, min, max, greedy, count + 1, t, p, &mut *k))
    }
}

pub struct Regex {
    alts: Vec<Vec<Node>>,
}

impl Regex {
    pub fn compile(pattern: &str) -> Result<Regex, Throw> {
        let mut p = Parser { c: pattern.chars().collect(), i: 0 };
        let alts = p.alt()?;
        if p.i < p.c.len() {
            return Err(iae("Unmatched closing ')'"));
        }
        Ok(Regex { alts })
    }
    pub fn full_match(&self, t: &[char]) -> bool {
        self.alts.iter().any(|a| m_seq(a, t, 0, &mut |p| p == t.len()))
    }
    /// First match starting at or after `from`: `(start, end)` in chars.
    pub fn find(&self, t: &[char], from: usize) -> Option<(usize, usize)> {
        for s in from..=t.len() {
            for a in &self.alts {
                let mut end = None;
                if m_seq(a, t, s, &mut |p| {
                    end = Some(p);
                    true
                }) {
                    return end.map(|e| (s, e));
                }
            }
        }
        None
    }
}

pub fn matches(text: &str, pattern: &str) -> Result<bool, Throw> {
    let t: Vec<char> = text.chars().collect();
    Ok(Regex::compile(pattern)?.full_match(&t))
}

/// `String.split(regex)` with limit 0: a leading empty string from a zero-width match is dropped and
/// trailing empty strings are removed.
pub fn split(text: &str, pattern: &str) -> Result<Vec<String>, Throw> {
    let re = Regex::compile(pattern)?;
    let t: Vec<char> = text.chars().collect();
    let sub = |a: usize, b: usize| t[a..b].iter().collect::<String>();
    let (mut parts, mut index, mut from) = (vec![], 0usize, 0usize);
    while from <= t.len() {
        let Some((s, e)) = re.find(&t, from) else { break };
        from = if e == s { e + 1 } else { e };
        if s == 0 && e == 0 {
            continue;
        }
        parts.push(sub(index, s));
        index = e;
    }
    if index == 0 && parts.is_empty() {
        return Ok(vec![text.to_string()]);
    }
    parts.push(sub(index, t.len()));
    while parts.last().is_some_and(|p| p.is_empty()) {
        parts.pop();
    }
    Ok(parts)
}

pub fn replace(text: &str, pattern: &str, rep: &str, all: bool) -> Result<String, Throw> {
    let re = Regex::compile(pattern)?;
    let mut lit_rep = String::new();
    let mut it = rep.chars();
    while let Some(c) = it.next() {
        match c {
            '$' => return Err(unsupported("group reference in replacement")),
            '\\' => lit_rep.push(it.next().ok_or_else(|| iae("character to be escaped is missing"))?),
            c => lit_rep.push(c),
        }
    }
    let t: Vec<char> = text.chars().collect();
    let (mut out, mut last, mut from) = (String::new(), 0usize, 0usize);
    while from <= t.len() {
        let Some((s, e)) = re.find(&t, from) else { break };
        out.extend(&t[last..s]);
        out += &lit_rep;
        last = e;
        from = if e == s { e + 1 } else { e };
        if !all {
            break;
        }
    }
    out.extend(&t[last..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sp(t: &str, p: &str) -> Vec<String> {
        split(t, p).unwrap()
    }

    #[test]
    fn split_matches_java() {
        assert_eq!(sp("a,b;;c", "[,;]"), ["a", "b", "", "c"]);
        assert_eq!(sp(",a", ","), ["", "a"]);
        assert_eq!(sp("a,,", ","), ["a"]);
        assert_eq!(sp("abc", ""), ["a", "b", "c"]);
        assert_eq!(sp("nomatch", ","), ["nomatch"]);
        assert_eq!(sp("a1b22c", "\\d+"), ["a", "b", "c"]);
        assert_eq!(sp("x  y z", "\\s+"), ["x", "y", "z"]);
        assert_eq!(sp("a.b", "\\."), ["a", "b"]);
        assert_eq!(sp("", ","), [""]);
    }

    #[test]
    fn matches_and_replace() {
        assert!(matches("abc123", "[a-z]+\\d+").unwrap());
        assert!(!matches("abc123x", "[a-z]+\\d+").unwrap());
        assert!(matches("cat", "cat|dog").unwrap());
        assert!(matches("colour", "colou?r").unwrap());
        assert!(matches("", "a*").unwrap());
        assert!(matches("aaa", "(?:a|b){2,3}").unwrap());
        assert!(!matches("aaaa", "a{2,3}").unwrap());
        assert!(matches("x-y", "[^,;]+").unwrap());
        assert!(matches("ab", "^ab$").unwrap());
        assert_eq!(replace("a  b   c", "\\s+", " ", true).unwrap(), "a b c");
        assert_eq!(replace("abc", "x*", "-", true).unwrap(), "-a-b-c-");
        assert_eq!(replace("aaa", "a", "b", false).unwrap(), "baa");
    }

    #[test]
    fn unsupported_features_throw() {
        for p in ["\\bfoo", "(?=a)b", "a++", "[a-z&&[^b]]", "(a)\\1", "\\p{L}"] {
            assert!(Regex::compile(p).is_err(), "{p}");
        }
        assert!(Regex::compile("*a").is_err());
        assert!(Regex::compile("(a").is_err());
    }
}
