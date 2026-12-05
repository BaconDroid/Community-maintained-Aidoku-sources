//! How a line reads: the character classes both passes share, and the rules
//! that give a line its Markdown shape.
//!
//! `markdown.rs` runs `dialogue_lines` over the finished document, and
//! `watermark.rs` runs `dialogue_line` on each line while it assembles one.
//! The two passes have to give the same answer, so both depend on this module
//! and it depends on neither: `markdown.rs` and `watermark.rs` do not depend
//! on each other.
//!
//! Three definitions carry every decision below: prose is the blocks
//! `PROSE_BLOCKS` names plus the whitespace of any script; a sign is neither
//! prose nor alphanumeric; a quote is one of `QUOTES`. The credit spells
//! itself with characters the prose blocks do not hold, which is what makes a
//! sign beside it and a letter inside it marks of its own.
//!
//! A fenced block is content. `Fences` reads the fence a line opens or closes
//! and answers whether that line is code, so the pass holding it leaves the
//! line exactly as its author wrote it. A fence runs across the paragraphs of
//! a document, so one `Fences` is created per document and stepped line by
//! line, in order, by both passes.
//!
//! This file is copied byte for byte into the other source: change one copy,
//! copy it over, and check the two still match.

use aidoku::alloc::{String, Vec};

/// The blocks a book is written in: the credit styles its words with letters
/// from other scripts, but the site censors its own prose with Latin
/// look-alikes, and those belong to the text.
const PROSE_BLOCKS: &[(char, char)] = &[
	('\u{0000}', '\u{007F}'), // Basic Latin
	('\u{0080}', '\u{00FF}'), // Latin-1 Supplement
	('\u{0100}', '\u{024F}'), // Latin Extended-A and B
	('\u{2000}', '\u{206F}'), // General Punctuation
];

const PAIRS: &[(char, char)] = &[
	('(', ')'),
	('[', ']'),
	('{', '}'),
	('<', '>'),
	('\u{AB}', '\u{BB}'),
	('\u{201A}', '\u{2018}'),
	('\u{201E}', '\u{201C}'),
	('\u{2018}', '\u{2019}'),
	('\u{2045}', '\u{2046}'),
	('\u{201C}', '\u{201D}'),
	('\u{2039}', '\u{203A}'),
];

const QUOTES: &[char] = &[
	'"', '\'', '\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}', '\u{AB}', '\u{BB}', '\u{2039}',
	'\u{203A}',
];

/// Prose is the blocks of `PROSE_BLOCKS`, and whitespace from anywhere: a gap
/// between two words is not a mark the credit left.
pub(crate) fn is_prose_char(ch: char) -> bool {
	ch.is_whitespace()
		|| PROSE_BLOCKS
			.iter()
			.any(|(start, end)| (*start..=*end).contains(&ch))
}

/// A sign from another script: a bracket, a dash, a bullet. It is not prose,
/// and it is not a letter either.
pub(crate) fn is_sign(ch: char) -> bool {
	!is_prose_char(ch) && !ch.is_alphanumeric()
}

pub(crate) fn is_quote(ch: char) -> bool {
	QUOTES.contains(&ch)
}

pub(crate) fn pair_close(open: char) -> Option<char> {
	PAIRS.iter().find(|pair| pair.0 == open).map(|pair| pair.1)
}

pub(crate) fn matching_opener(close: char) -> Option<char> {
	PAIRS.iter().find(|pair| pair.1 == close).map(|pair| pair.0)
}

/// The fence a document is inside: the marker of the run that opened it, and
/// how wide that run was.
#[derive(Default)]
pub(crate) struct Fences {
	open: Option<(char, usize)>,
}

/// The run of backticks or tildes a line starts with: the marker, how wide
/// the run is, and what follows it.
fn fence_run(line: &str) -> Option<(char, usize, &str)> {
	let trimmed = line.trim_start();
	let first = trimmed.chars().next()?;
	if first != '`' && first != '~' {
		return None;
	}
	let width = trimmed.chars().take_while(|ch| *ch == first).count();
	(width >= 3).then_some((first, width, &trimmed[width..]))
}

impl Fences {
	/// Step one line, in document order, and answer whether the line is code:
	/// a fence marker, or a line inside a fence. A fence closes only on a run
	/// of its own marker, at least as wide as the run that opened it, with
	/// nothing after it. A backtick fence takes no backtick in its opening
	/// line, so a line of prose that starts with inline code is not a fence.
	pub(crate) fn step(&mut self, line: &str) -> bool {
		let Some((marker, width, rest)) = fence_run(line) else {
			return self.open.is_some();
		};
		let Some((open_marker, open_width)) = self.open else {
			if marker == '`' && rest.contains('`') {
				return false;
			}
			self.open = Some((marker, width));
			return true;
		};
		if marker == open_marker && width >= open_width && rest.trim().is_empty() {
			self.open = None;
		}
		true
	}
}

fn quote_counterpart(quote: char, from_opener: bool) -> Option<char> {
	if !is_quote(quote) {
		return None;
	}
	if quote.is_ascii() {
		return Some(quote);
	}
	if from_opener {
		pair_close(quote)
	} else {
		matching_opener(quote)
	}
}

/// A quote may front the marks of a dialogue line: it is set aside so the marks
/// are still read as the opener, then put back in front of the result.
///
/// These rules decide how a line reads as Markdown, not what the credit left
/// behind. `watermark::clean_line` calls them as well: `strip` removes the
/// leading sign run before any sentence is assembled, so a pass placed after
/// the watermark step never sees the dash the rule must produce (40 of 360
/// corpus chapters lose their em dash that way).
pub(crate) fn dialogue_line(line: &str) -> String {
	let lead_end = line.len()
		- line
			.trim_start_matches(|ch| is_sign(ch) || is_quote(ch) || ch == ' ')
			.len();
	let lead = &line[..lead_end];
	let Some(quote) = lead.chars().find(|ch| is_quote(*ch)) else {
		return dialogue_marks(line);
	};
	if !lead.chars().any(is_sign) {
		return dialogue_marks(line);
	}
	// The spaces past the last word are a Markdown hard break: the branch below
	// trims the end of the line, so they are put back on its result.
	let trailing = &line[line.trim_end().len()..];
	let rest = &line[lead_end..];
	// The closer need not be the last character: a line may close its speech
	// and keep talking.
	let closes = quote_counterpart(quote, true).is_some_and(|close| rest.contains(close));
	// The closing marker names the family to keep, and it has to be the
	// counterpart of the opener: a half-quoted line is not a quotation.
	if !closes {
		// The line closes on some other quote: keep a quote, the one that expects it.
		if let Some(open) = line
			.trim_end()
			.chars()
			.next_back()
			.and_then(|close| quote_counterpart(close, false))
		{
			let mut out = String::from(open);
			if lead.ends_with(' ') {
				out.push(' ');
			}
			out.push_str(rest);
			return out;
		}
		// The closer answered the quote we just threw away, so it would hang.
		let kept = rest.trim_end();
		let kept = match kept.chars().next_back() {
			Some(ch) if !is_quote(ch) && matching_opener(ch).is_some() => {
				kept.strip_suffix(ch).unwrap_or(kept)
			}
			_ => kept,
		};
		let mut out = String::from("\u{2014}");
		if lead.ends_with(' ') {
			out.push(' ');
		}
		out.push_str(kept);
		out.push_str(trailing);
		return out;
	}
	let mut out = String::from(quote);
	out.push_str(rest);
	out
}

fn leading_sign_len(text: &str) -> usize {
	text.len() - text.trim_start_matches(is_sign).len()
}

fn trailing_sign_start(text: &str) -> usize {
	text.trim_end_matches(is_sign).len()
}

fn wrapped_text(line: &str, mark_end: usize) -> Option<String> {
	let trimmed = line.trim_end();
	let last = trimmed.chars().next_back()?;
	if !is_sign(last) {
		return None;
	}
	let close_start = trailing_sign_start(trimmed);
	if close_start <= mark_end {
		return None;
	}
	let inner = line[mark_end..close_start].trim();
	// The spaces past the closing sign are outside the wrapping: they are the
	// Markdown hard break, and dropping them joins the line to the next one.
	(!inner.is_empty()).then(|| {
		let mut out = String::from(inner);
		out.push_str(&line[trimmed.len()..]);
		out
	})
}

/// The leading run of signs becomes an em dash, and a line that opens and
/// closes with signs keeps only the prose between them.
///
/// These rules decide how a line reads as Markdown, not what the credit left
/// behind. `watermark::clean_line` calls `dialogue_line` for the same reason
/// given there: the dash has to exist before any sentence is assembled.
fn dialogue_marks(line: &str) -> String {
	let mark_end = leading_sign_len(line);
	if mark_end == 0 {
		return line.into();
	}
	if let Some(inner) = wrapped_text(line, mark_end) {
		return inner;
	}
	let mut start = mark_end;
	loop {
		let rest = &line[start..];
		let trimmed = rest.trim_start();
		let spaces = rest.len() - trimmed.len();
		let end = leading_sign_len(trimmed);
		if end == 0 {
			start += spaces;
			break;
		}
		start += spaces + end;
	}
	let rest = &line[start..];
	let Some(first) = rest.chars().next() else {
		return line.into();
	};
	if !is_prose_char(first) {
		return line.into();
	}
	let mut out = String::from("\u{2014}");
	if line[..start]
		.chars()
		.next_back()
		.is_some_and(|ch| ch.is_whitespace())
	{
		out.push(' ');
	}
	out.push_str(rest);
	out
}

/// Decide every line of a finished document, in order. A line inside a fence
/// is content and comes back untouched, fence markers included.
pub(crate) fn dialogue_lines(text: &str) -> String {
	let mut fences = Fences::default();
	text.lines()
		.map(|line| {
			if fences.step(line) {
				line.into()
			} else {
				dialogue_line(line)
			}
		})
		.collect::<Vec<String>>()
		.join("\n")
}

#[cfg(test)]
mod tests {
	use aidoku_test::aidoku_test;

	/// The two trailing spaces of a Markdown hard break sit outside the
	/// wrapping signs; a pass that removes the signs must not remove them.
	/// An asterisk is Basic Latin prose, not a sign, so `*Hello*` is left
	/// whole by the same rule.
	#[aidoku_test]
	fn a_wrapped_line_keeps_its_hard_break() {
		assert_eq!(super::dialogue_marks("\u{276f}Hello\u{276f}  "), "Hello  ");
		assert_eq!(super::dialogue_marks("*Hello*  "), "*Hello*  ");
	}

	/// The document pass reads the quote fronting a line of marks with the
	/// quote-aware rule, the same one the watermark pass calls: whichever pass
	/// holds the line, the answer is the same.
	#[aidoku_test]
	fn a_quote_fronting_the_marks_is_read_alike() {
		let line = "\u{276f} \"Hello";
		assert_eq!(super::dialogue_lines(line), super::dialogue_line(line));
	}

	/// A fence of tildes is a fence: the lines inside it are content.
	#[aidoku_test]
	fn a_tilde_fence_keeps_its_lines() {
		let out = super::dialogue_lines("~~~\n\u{276f} code\n~~~");
		assert_eq!(out, "~~~\n\u{276f} code\n~~~");
	}

	/// A fence closes only on a run of its own marker, at least as wide as the
	/// run that opened it: a shorter run inside it is a line of the code.
	#[aidoku_test]
	fn a_narrower_run_inside_a_fence_is_code() {
		let out = super::dialogue_lines("````\n```\n\u{276f} x\n````");
		assert_eq!(out, "````\n```\n\u{276f} x\n````");
	}

	/// The opening line of a fence may name a language after its marker.
	#[aidoku_test]
	fn an_opening_fence_takes_an_info_string() {
		let out = super::dialogue_lines("```rust\n\u{276f} x\n```");
		assert_eq!(out, "```rust\n\u{276f} x\n```");
	}

	/// A backtick fence takes no backtick in its opening line, so a line of
	/// prose that starts with inline code does not open a fence.
	#[aidoku_test]
	fn a_line_of_inline_code_is_not_a_fence() {
		let mut fences = super::Fences::default();
		assert!(!fences.step("```inline code```"));
	}
}
