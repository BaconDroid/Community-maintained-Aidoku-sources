//! Match characters rather than wording: the injected credit rotates through Unicode look-alikes.
//!
//! `markdown.rs` calls `strip` once per paragraph when the `hide_watermark`
//! setting is on. Three definitions carry every decision below: prose is the
//! blocks `PROSE_BLOCKS` names plus the whitespace of any script; a sign is
//! neither prose nor alphanumeric; a foreign character is outside prose and
//! alphanumeric, which is how the credit spells itself.
//!
//! Two detections carry the pass: a credit spelled out letter by letter, and
//! a site name. The rules run in this order, one block at a time:
//!
//! 1. `strip_injected` removes a credit spelled out letter by letter. The run
//!    starts on a letter outside any word with a separator after it, and reads
//!    letter by letter from there: never two letters together, one gap width
//!    through the whole run - all blank or all not -, no bracket inside it,
//!    and four letters and four separators at the least. The gap it leaves
//!    snaps to one space or a step of four, so indentation keeps its rung;
//! 2. `clean_line` decides each sentence on its own: a site name takes the
//!    sentence and plain prose stays. A site name is a dot preceded by a label
//!    of at least three domain characters and followed by at least three
//!    alphanumeric characters whose first one is lowercase, read through the
//!    parentheses of a broken word: the text keeps them, and a broken word
//!    takes its whole sentence. A URL inside a bracket group takes the group
//!    and leaves the sentence standing - a word sequence is not a sentence;
//! 3. `strip` glues the kept sentences back together.
//!
//! Set aside beside the two detections, they run between steps 1 and 2 and
//! stay as they are: `dialogue_line` keeps the quote a dialogue line opens
//! with, and leaves an em dash where the marks answer nothing;
//! `without_dead_pairs` takes a note the site hangs on a bracket group -
//! a sign beside names it, the credit's own spelling beside it names it
//! too, and a letter inside makes it words; a URL in the content takes the
//! group; and a foreign letter takes it whole, parentheses included.
//! `sentences` cuts what is left into sentences, so a credit can go
//! without the sentence beside it; and `clean_credit_sentence` takes a
//! credit that spells itself in one word, mark by mark.
//!
//! Two constraints come from the corpus and look like bugs otherwise. An
//! extension of two characters is a file name in the corpus, so
//! `focusboost.sh:` in a script log stays a line of the story and three
//! characters set the threshold - unless a slash follows the extension,
//! which is a URL path and names the address before the guard is asked;
//! and the credit styles its own letters, so a look-alike in the extension
//! counts as one and still names the address.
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
	('\u{2045}', '\u{2046}'),
];

const SPELLED_MIN_LETTERS: usize = 4;
const SPELLED_MIN_SEPARATORS: usize = 4;

const SENTENCE_ENDS: &[char] = &[
	'.', '!', '?', '\u{2026}', '\u{203C}', '\u{203D}', '\u{2047}', '\u{2048}', '\u{2049}',
];

/// A line break ends a line, so it never separates two words.
const LINE_BREAKS: &[char] = &['\n', '\r'];

// -- primitives --

/// Prose is the blocks of `PROSE_BLOCKS`, and whitespace from anywhere: a gap
/// between two words is not a mark the credit left.
fn is_prose_char(ch: char) -> bool {
	ch.is_whitespace()
		|| PROSE_BLOCKS
			.iter()
			.any(|(start, end)| (*start..=*end).contains(&ch))
}

/// A sign from another script: a bracket, a dash, a bullet. It is not prose,
/// and it is not a letter either.
fn is_sign(ch: char) -> bool {
	!is_prose_char(ch) && !ch.is_alphanumeric()
}

/// A letter or digit from another script, which is what the credit spells
/// itself with.
fn is_foreign(ch: char) -> bool {
	!is_prose_char(ch) && ch.is_alphanumeric()
}

fn is_separator(ch: char) -> bool {
	!ch.is_alphanumeric() && !LINE_BREAKS.contains(&ch)
}

fn is_domain_char(ch: char) -> bool {
	ch.is_alphanumeric() || ch == '-'
}

fn pair_close(open: char) -> Option<char> {
	PAIRS.iter().find(|pair| pair.0 == open).map(|pair| pair.1)
}

fn matching_opener(close: char) -> Option<char> {
	PAIRS.iter().find(|pair| pair.1 == close).map(|pair| pair.0)
}

fn bracket_close(open: char) -> Option<char> {
	pair_close(open)
}

/// A mark the credit puts around its word: neither a letter nor a digit, nor
/// the punctuation a sentence keeps.
fn is_credit_mark(ch: char) -> bool {
	!ch.is_alphanumeric() && !SENTENCE_ENDS.contains(&ch) && !matches!(ch, ',' | ';' | ':')
}

/// A token that carries at least one credit mark and no letter or digit: `#`,
/// `***`, or a mark still holding the sentence's punctuation, as `#.` does.
/// A bare `,` or `.` is the sentence's, not the credit's.
fn is_mark_token(word: &str) -> bool {
	!word.is_empty() && word.chars().all(is_credit_mark)
}

/// The marks a credit left on one side, past the spaces that touch it.
fn count_marks(side: impl Iterator<Item = char>) -> usize {
	let mut count = 0;
	let mut seen = false;
	for ch in side {
		if ch == ' ' && !seen {
			count += 1;
			continue;
		}
		if ch.is_whitespace() || ch.is_alphanumeric() {
			break;
		}
		seen = true;
		count += 1;
	}
	count
}

fn spelled_run(text: &[char], start: usize) -> Option<usize> {
	if !text.get(start).is_some_and(|ch| ch.is_alphabetic()) {
		return None;
	}
	if start > 0 && text[start - 1].is_alphanumeric() {
		return None;
	}
	// An apostrophe belongs to the word it follows, so the run must not start
	// inside a contraction.
	if start > 1 && matches!(text[start - 1], '\'' | '\u{2019}') && text[start - 2].is_alphabetic()
	{
		return None;
	}
	if !is_separator(*text.get(start + 1)?) {
		return None;
	}
	let mut at = start + 1;
	let mut letters = 1;
	let mut end = at;
	let mut spaced: Option<bool> = None;
	loop {
		let before = at;
		let mut blanks = 0;
		while text
			.get(at)
			.is_some_and(|ch| is_separator(*ch) && pair_close(*ch).is_none())
		{
			if text[at].is_whitespace() {
				blanks += 1;
			}
			at += 1;
		}
		if at == before {
			break;
		}
		let spaced_here = blanks > 0;
		match spaced {
			None => spaced = Some(spaced_here),
			Some(first) if first != spaced_here => break,
			_ => {}
		}
		let Some(letter) = text.get(at) else {
			break;
		};
		if !letter.is_alphabetic() {
			break;
		}
		if text.get(at + 1).is_some_and(|next| next.is_alphanumeric()) {
			break;
		}
		letters += 1;
		at += 1;
		end = at;
	}
	let separators = text[start..end]
		.iter()
		.filter(|ch| !ch.is_alphanumeric())
		.count();
	(letters >= SPELLED_MIN_LETTERS && separators >= SPELLED_MIN_SEPARATORS).then_some(end)
}

/// A credit wears marks on both sides of its word. With a mark on each side they
/// are its own and leave with it; with one side bare, the mark belongs to the
/// text and stays. The counts need not agree: `##` before and `#` after is still
/// one credit.
fn strip_marked_word(words: &[&str]) -> Vec<String> {
	let mut kept: Vec<String> = Vec::new();
	let mut at = 0;
	while at < words.len() {
		let word = words[at];
		at += 1;
		if word.chars().any(is_foreign) {
			let left = kept
				.iter()
				.rev()
				.take_while(|mark| is_mark_token(mark))
				.count();
			let right = words[at..]
				.iter()
				.take_while(|mark| is_mark_token(mark))
				.count();
			if left > 0 && right > 0 {
				kept.truncate(kept.len() - left);
				// A mark token can carry the sentence's own punctuation, as `#.`
				// does. It is not a mark and comes back against the last word.
				let kept_punctuation: String = words[at..at + right]
					.iter()
					.flat_map(|mark| mark.chars())
					.filter(|ch| !is_credit_mark(*ch))
					.collect();
				at += right;
				if let Some(last) = kept.last_mut() {
					last.push_str(&kept_punctuation);
				}
				continue;
			}
		}
		kept.push(word.into());
	}
	kept
}

// -- level: word --

fn strip_injected(markdown: &str) -> String {
	let text: Vec<char> = markdown.chars().collect();
	let mut output = String::default();
	let mut index = 0;
	while index < text.len() {
		let Some(span) = spelled_run(&text, index) else {
			output.push(text[index]);
			index += 1;
			continue;
		};
		let left = count_marks(output.chars().rev());
		let right = count_marks(text[span..].iter().copied());
		for _ in 0..left {
			output.pop();
		}
		let mut after = 0;
		while text.get(span + right + after) == Some(&' ') {
			after += 1;
		}
		let resume = span + right + after;
		let trailing = output.chars().rev().take_while(|ch| *ch == ' ').count();
		let gap = trailing + after;
		// Snap the gap around an injection down to its nearest bound: one space,
		// then steps of four, so indentation and alignment keep their rung.
		let bound = if gap < 4 { 1 } else { gap / 4 * 4 };
		while output.ends_with(' ') {
			output.pop();
		}
		if text.get(resume).is_some_and(|ch| !ch.is_whitespace()) {
			for _ in 0..bound {
				output.push(' ');
			}
		}
		index = resume;
	}
	output
}

// -- level: bracket group --

/// The first word past the marks and spaces on one side of a bracket group,
/// letters from another script and all: that word is the credit the note
/// hangs on, whether the group touches it or keeps a space.
fn credit_beside(text: &[char], mut index: isize, step: isize) -> bool {
	loop {
		let Some(ch) = usize::try_from(index).ok().and_then(|at| text.get(at)) else {
			return false;
		};
		if ch.is_alphanumeric() {
			break;
		}
		index += step;
	}
	let mut foreign = false;
	while let Some(ch) = usize::try_from(index).ok().and_then(|at| text.get(at)) {
		if !ch.is_alphanumeric() {
			break;
		}
		foreign |= is_foreign(*ch);
		index += step;
	}
	foreign
}

fn without_dead_pairs(line: &str) -> String {
	let mut text: Vec<char> = line.chars().collect();
	loop {
		// Every open pair, matched by a stack so mixed and nested brackets line
		// up with their own closer.
		let mut stack: Vec<usize> = Vec::new();
		let mut pairs: Vec<(usize, usize)> = Vec::new();
		for (at, ch) in text.iter().enumerate() {
			if bracket_close(*ch).is_some() {
				stack.push(at);
				continue;
			}
			if let Some(&open) = stack.last()
				&& bracket_close(text[open]) == Some(*ch)
			{
				stack.pop();
				pairs.push((open, at));
			}
		}
		// A pair is recorded when its closer is reached, so the list already runs
		// from the innermost pair outwards, which is the order they are decided in.
		let mut changed = false;
		for (open, close_at) in pairs {
			let content = &text[open + 1..close_at];
			// The site hangs its note on the marks around a credit: a sign
			// beside the group names it, and a letter inside makes it words.
			// A chapter number between title marks has no letter and stays.
			let mut left = open;
			while left > 0 && text[left - 1].is_whitespace() {
				left -= 1;
			}
			let mut right = close_at + 1;
			while right < text.len() && text[right].is_whitespace() {
				right += 1;
			}
			// A single letter between the brackets is a word the site broke to
			// dodge filters: the broken-word rule owns it, and a credit beside
			// it is the spelling the word is made of, not a note's hang.
			let wedged = close_at == open + 2;
			let beside = (left > 0 && is_sign(text[left - 1]))
				|| (right < text.len() && is_sign(text[right]))
				|| (!wedged
					&& (credit_beside(&text, left as isize - 1, -1)
						|| credit_beside(&text, right as isize, 1)));
			// A URL inside the group names it as well: a word sequence is not
			// a sentence, so the group goes and the sentence stays around it.
			// A foreign letter in the content is the credit's own spelling:
			// the group leaves whole, parentheses included, so the word pass
			// never gets to take the inside and leave the brackets behind.
			let inner: String = content.iter().collect();
			if (beside && content.iter().any(|ch| ch.is_alphabetic()))
				|| has_domain(&inner)
				|| content.iter().any(|ch| is_foreign(*ch))
			{
				let mut close_end = close_at + 1;
				if text.get(close_end) == Some(&' ') && (open == 0 || text[open - 1] == ' ') {
					close_end += 1;
				}
				text.drain(open..close_end);
				changed = true;
				break;
			}
		}
		if !changed {
			break;
		}
	}
	text.into_iter().collect()
}

// -- level: sentence --

fn sentences(text: &str) -> Vec<String> {
	let chars: Vec<char> = text.chars().collect();
	let mut out: Vec<String> = Vec::new();
	let mut start = 0;
	for (index, ch) in chars.iter().enumerate() {
		if !SENTENCE_ENDS.contains(ch) {
			continue;
		}
		let mut end = index + 1;
		while end < chars.len() && matching_opener(chars[end]).is_some() {
			end += 1;
		}
		let mut next = end;
		while next < chars.len() && chars[next].is_whitespace() {
			next += 1;
		}
		if next > end {
			out.push(chars[start..end].iter().collect());
			start = next;
		}
	}
	if start < chars.len() {
		out.push(chars[start..].iter().collect());
	}
	out
}

/// True when the sentence carries a domain-shaped token: a dot with a label
/// of at least three domain characters before it, and at least three
/// alphanumeric characters after it whose first one is lowercase. The
/// parentheses of a broken word are invisible here: the rule reads through
/// them and the text keeps them. An uppercase letter after the dot begins a
/// sentence (`offer.His`), it does not extend a name.
fn has_domain(sentence: &str) -> bool {
	let chars: Vec<char> = sentence
		.chars()
		.filter(|ch| !matches!(ch, '(' | ')'))
		.collect();
	(0..chars.len()).any(|at| {
		chars[at] == '.'
			&& chars[..at]
				.iter()
				.rev()
				.take_while(|ch| is_domain_char(**ch))
				.count() > 2
			&& chars
				.get(at + 1)
				.is_some_and(|ch| ch.is_alphabetic() && ch.is_lowercase())
			&& {
				// Three characters name an extension, two only when a slash
				// follows: `co/chapter-1` is a URL path, `sh:` in
				// `focusboost.sh:` is a file name and stays.
				let tail = chars[at + 2..]
					.iter()
					.take_while(|ch| ch.is_alphanumeric())
					.count();
				tail >= 2 || (tail >= 1 && chars.get(at + 2 + tail) == Some(&'/'))
			}
	})
}

/// A letter wrapped in parentheses inside a word is a site name broken up to
/// dodge filters: `fr(e)webnovel` spells a domain, it is not prose.
/// A bracket that opens or closes a word: every neighbour that exists is a letter,
/// and at least one neighbour exists. A digit or a space beside it is a stat line
/// or a detached parenthesis, not a domain broken up to dodge filters.
fn bracket_inside_word(chars: &[char], at: usize, close: char) -> bool {
	if chars.get(at + 2) != Some(&close) {
		return false;
	}
	let left = at.checked_sub(1).and_then(|index| chars.get(index));
	let right = chars.get(at + 3);
	(left.is_some() || right.is_some())
		&& left.is_none_or(|ch| ch.is_alphabetic())
		&& right.is_none_or(|ch| ch.is_alphabetic())
		&& !chars.iter().any(|ch| ch.is_numeric())
}

fn has_broken_word(sentence: &str) -> bool {
	sentence.split_whitespace().any(|word| {
		let chars: Vec<char> = word.chars().collect();
		chars.iter().enumerate().any(|(at, ch)| {
			bracket_close(*ch).is_some_and(|close| bracket_inside_word(&chars, at, close))
		})
	})
}

fn clean_credit_sentence(text: &str) -> Option<String> {
	// A sign is decoration: it goes and the word stays. A run of signs between
	// two letters becomes one space, so the words it separated stay two words.
	// A letter from another script is the credit's own spelling: the word goes.
	let words = strip_marked_word(&text.split_whitespace().collect::<Vec<&str>>());
	let mut kept: Vec<String> = Vec::new();
	for word in &words {
		let chars: Vec<char> = word.chars().collect();
		let mut clean = String::default();
		let mut at = 0;
		while at < chars.len() {
			if !is_sign(chars[at]) {
				clean.push(chars[at]);
				at += 1;
				continue;
			}
			let from = at;
			while at < chars.len() && is_sign(chars[at]) {
				at += 1;
			}
			let before = from
				.checked_sub(1)
				.and_then(|i| chars.get(i))
				.is_some_and(|prev| prev.is_alphanumeric());
			let after = chars.get(at).is_some_and(|next| next.is_alphanumeric());
			if before && after {
				clean.push(' ');
			}
		}
		if clean.is_empty() {
			continue;
		}
		if clean.chars().any(is_foreign) {
			continue;
		}
		kept.push(clean);
	}
	(!kept.is_empty()).then(|| kept.join(" "))
}

fn clean_line(line: &str) -> Option<String> {
	let cleaned = without_dead_pairs(line);
	let line = cleaned.as_str();
	if line.trim().is_empty() {
		return None;
	}
	let mut parts: Vec<String> = Vec::new();
	for sentence in sentences(line) {
		let sentence = sentence.trim();
		if has_domain(sentence) || has_broken_word(sentence) {
			continue;
		}
		if !sentence.chars().any(|ch| !is_prose_char(ch)) {
			parts.push(sentence.into());
		} else if let Some(cleaned) = clean_credit_sentence(sentence) {
			parts.push(cleaned);
		}
	}
	(!parts.is_empty()).then(|| parts.join(" "))
}

// -- level: paragraph --

fn paragraph(lines: Vec<String>) -> String {
	lines.join("\n").trim_end().into()
}

/// Takes one block, not a document: the caller already split the text.
/// The fence a document holds open. A fence runs across paragraphs, so one
/// `Fences` is stepped by every line, in order; a line inside one is code and
/// leaves the watermark pass untouched.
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

/// Takes one block, not a document: the caller already split the text.
/// `fences` belongs to the document, not to the block: a fence runs across
/// the paragraphs, and both passes step the same one, line by line, in order.
pub(crate) fn strip(block: &str, fences: &mut Fences) -> String {
	let mut kept: Vec<String> = Vec::new();
	for line in block.trim().lines() {
		if fences.step(line) {
			kept.push(line.into());
			continue;
		}
		if let Some(cleaned) = clean_line(&strip_injected(line)) {
			kept.push(cleaned);
		}
	}
	paragraph(kept)
}

#[cfg(test)]
mod tests {
	use super::Fences;
	use aidoku_test::aidoku_test;

	#[aidoku_test]
	fn an_unclosed_bracket_after_a_credit_does_not_panic() {
		let cleaned = super::strip("\u{444} (", &mut Fences::default());
		assert!(!cleaned.contains('\u{444}'));
	}

	/// A file name is not a domain: `focusboost.sh: 600 points shifted` is a
	/// line of a script log, and the sentence around it is the story.
	#[aidoku_test]
	fn a_file_name_is_not_a_domain() {
		let cleaned = super::strip(
			"focusboost.sh: 600 points shifted to Focus",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "focusboost.sh: 600 points shifted to Focus");
	}

	/// The apostrophe of a contraction belongs to the word: the spelled credit
	/// that follows it must not swallow it.
	#[aidoku_test]
	fn a_contraction_keeps_its_apostrophe() {
		let cleaned = super::strip(
			"it wasn't \u{b0}* N  v  l  i  g  h  t *\u{b0} normal",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "it wasn't normal");
	}

	/// The credit styles the letters of its own extension: a look-alike is
	/// alphanumeric all the same, so the extension still names a domain.
	#[aidoku_test]
	fn a_styled_extension_still_names_a_domain() {
		let cleaned = super::strip(
			"The source of this c\u{1d4f8}ntent is freweovel.co\u{271}.",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "");
	}

	/// An extension names a domain from three letters on, anywhere in a line
	/// of the story.
	#[aidoku_test]
	fn a_three_letter_extension_is_a_domain() {
		let cleaned = super::strip("See novel-fire.xyz for more.", &mut Fences::default());
		assert_eq!(cleaned, "");
	}

	/// The label may end on a letter the prose blocks do not hold: the dot
	/// still opens the extension.
	#[aidoku_test]
	fn a_label_ending_in_a_foreign_letter_is_a_domain() {
		let cleaned = super::strip(
			"Follow curr\u{1d4b6}nt nov\u{1d4b6}ls on f\u{027e}ewe\u{0251}n\u{04b3}ve\u{026d}.com.",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "");
	}

	/// A dot followed by a capital begins a sentence; it does not extend the
	/// word before it into a name.
	#[aidoku_test]
	fn a_capital_after_a_period_is_not_a_domain() {
		let line = "he was in a rush and had no idea of the implications of the offer.His gut told him not to go";
		assert_eq!(super::strip(line, &mut Fences::default()), line);
	}

	/// A label of one or two characters does not name a domain, whatever
	/// the extension after the dot says.
	#[aidoku_test]
	fn a_short_label_does_not_name_a_domain() {
		let line = "See a.xyz for more of the story";
		assert_eq!(super::strip(line, &mut Fences::default()), line);
	}

	/// A wrap on either edge of the word is still a broken word: the
	/// sentence goes with it.
	#[aidoku_test]
	fn a_wrap_on_a_word_edge_takes_the_sentence() {
		assert_eq!(
			super::strip("Read at (f)reewebnovel now", &mut Fences::default()),
			""
		);
		assert_eq!(
			super::strip("Read at freewebnove(l) now", &mut Fences::default()),
			""
		);
		assert_eq!(
			super::strip("Read at (f)reewebnove(l) now", &mut Fences::default()),
			""
		);
	}

	/// A parenthesis standing alone between spaces is punctuation, not a
	/// word the site broke: the line stays.
	#[aidoku_test]
	fn a_detached_parenthesis_is_not_a_broken_word() {
		let line = "See (f) reewebnovel here";
		assert_eq!(super::strip(line, &mut Fences::default()), line);
	}

	/// The parentheses around one letter of the label do not hide the
	/// extension that follows it.
	#[aidoku_test]
	fn a_parenthesized_label_still_carries_its_extension() {
		let cleaned = super::strip(
			"This chapter is updated by fr(e)ew\u{1d4b6}bn(o)vel.com",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "");
	}

	/// The word a parenthesis broke takes its whole sentence; the parentheses
	/// themselves are prose and stay in the text.
	#[aidoku_test]
	fn a_broken_word_takes_the_sentence() {
		let cleaned = super::strip(
			"The source of this content is fre(e)webnovel",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "");
	}

	/// A parenthesis that holds no broken word is prose: the line comes back
	/// with it.
	#[aidoku_test]
	fn an_innocent_parenthesis_stays() {
		let line = "He said (hello there) softly";
		assert_eq!(super::strip(line, &mut Fences::default()), line);
	}

	/// A sequence of words in parentheses takes its sentence when one of the
	/// words inside is broken.
	#[aidoku_test]
	fn a_parenthesized_sequence_with_a_broken_word_takes_the_sentence() {
		let cleaned = super::strip(
			"The site posted (read fre(e)webnovel here) daily",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "");
	}

	/// A dot the site wrapped in parentheses still opens the extension.
	#[aidoku_test]
	fn a_wrapped_dot_still_opens_the_extension() {
		let cleaned = super::strip(
			"New novel chapters are published on free(w)ebnovel(.)com",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "");
	}

	/// The bracket rule keeps its reach on the brackets the parentheses pass
	/// does not touch.
	#[aidoku_test]
	fn a_square_bracketed_word_still_goes() {
		let cleaned = super::strip("The source is fr[e]webnovel.", &mut Fences::default());
		assert_eq!(cleaned, "");
	}

	/// A wrap on the label's last letter sits between the word and the dot:
	/// the rule reads through the parentheses and the address opens.
	#[aidoku_test]
	fn a_wrap_before_the_dot_still_leaves_an_address() {
		let cleaned = super::strip(
			"This chapter is updat\u{1d4b6}d by fre(e)webnov(l).com",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "");
	}

	/// The credit spells itself letter by letter between marks: every style
	/// the corpus uses goes with the marks.
	#[aidoku_test]
	fn a_spelled_credit_goes_in_every_corpus_style() {
		assert_eq!(
			super::strip(
				"Even {N*o*v*e*l*i*g*h*t} Punchnoi failed to keep up with her.",
				&mut Fences::default()
			),
			"Even Punchnoi failed to keep up with her."
		);
		assert_eq!(
			super::strip(
				"Look. [N O V E L I G H T] Even the palace maids were looking at me.",
				&mut Fences::default()
			),
			"Look. Even the palace maids were looking at me."
		);
		assert_eq!(
			super::strip(
				"I could /N_o_v_e_l_i_g_h_t/ see all of the water evaporate.",
				&mut Fences::default()
			),
			"I could see all of the water evaporate."
		);
		assert_eq!(
			super::strip(
				"Stella voiced a thought similar to <<N.o.v.e.l.i.g.h.t>> mine.",
				&mut Fences::default()
			),
			"Stella voiced a thought similar to mine."
		);
	}

	/// A line of stats and a translator tag keep their separators: they are
	/// not a credit spelling itself.
	#[aidoku_test]
	fn stats_and_a_translator_tag_stay() {
		let stats = "Strength: 3.8 -> 3.9 (+0.1)";
		assert_eq!(super::strip(stats, &mut Fences::default()), stats);
		let tag = "[T/N: Great Hall -> Temple]";
		assert_eq!(super::strip(tag, &mut Fences::default()), tag);
	}

	/// A note the site hangs on the signs around its credit goes with the
	/// group, even though the words inside are prose.
	#[aidoku_test]
	fn a_note_on_the_signs_goes_with_its_group() {
		let cleaned = super::strip(
			"not only daring to oppose the absolute \u{2740} \u{2740} (Don\u{2019}t copy, read here) power of the Queen",
			&mut Fences::default(),
		);
		assert_eq!(
			cleaned,
			"not only daring to oppose the absolute power of the Queen"
		);
	}

	/// The note the site hangs before the credit goes the same way.
	#[aidoku_test]
	fn a_note_before_the_credit_goes_with_its_group() {
		let cleaned = super::strip(
			"I recognize myself, and that is \u{2740} N\u{43e}v\u{435}l\u{3b9}ght \u{2740} (Original source) enough",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "I recognize myself, and that is enough");
	}

	/// A chapter number between title marks holds no letter: it stays, how
	/// many digits it carries.
	#[aidoku_test]
	fn a_chapter_number_between_signs_stays() {
		let cleaned = super::strip(
			"The title \u{2726} (99) \u{2726} continues",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "The title (99) continues");
	}

	/// A URL inside a bracket group is a word sequence, not a sentence: the
	/// group goes and the sentence stays around it.
	#[aidoku_test]
	fn a_url_inside_a_group_takes_the_group() {
		let cleaned = super::strip(
			"He said (read freewebnovel.com now) loudly",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "He said loudly");
	}

	/// The floor is four on each side: three letters with three separators
	/// is not a spelling.
	#[aidoku_test]
	fn three_letters_with_three_separators_stay() {
		let line = "He kept [f-r-e-e] as is";
		assert_eq!(super::strip(line, &mut Fences::default()), line);
	}

	/// An empty pair nobody emptied stays as it is.
	#[aidoku_test]
	fn an_empty_pair_is_left_alone() {
		let line = "Your Contribution: <>";
		assert_eq!(super::strip(line, &mut Fences::default()), line);
	}

	/// A group holding a foreign letter leaves whole, parentheses included:
	/// the word pass never gets to take the inside and leave a bracket.
	#[aidoku_test]
	fn a_group_with_a_foreign_letter_leaves_whole() {
		let cleaned = super::strip(
			"He said (on N\u{43e}v\u{435}l\u{1d692}ght) now",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "He said now");
	}

	/// The note hangs on the credit's spelling: marks and spaces between the
	/// two, or none at all, and the group leaves with the note inside it.
	#[aidoku_test]
	fn a_note_beside_the_credit_goes_with_its_group() {
		let cleaned = super::strip(
			"I * N\u{43e}\u{432}\u{435}\u{43b}\u{3b9}ght * (Continue reading) was going to have a headache again for a while.",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "I was going to have a headache again for a while.");
		let glued = super::strip(
			"I recognize myself, and that is N\u{43e}\u{432}\u{435}\u{43b}\u{3b9}ght(Original source) enough",
			&mut Fences::default(),
		);
		assert_eq!(glued, "I recognize myself, and that is enough");
	}

	/// The run needs no marks around it: four letters with four separators
	/// are the spelling wherever the line puts them, at its start or its end.
	#[aidoku_test]
	fn an_unmarked_spelled_credit_goes() {
		assert_eq!(
			super::strip(
				"it wasn't N  v  l  i  g  h  t normal",
				&mut Fences::default()
			),
			"it wasn't normal"
		);
		assert_eq!(
			super::strip("N  v  l  i  g  h  t was here", &mut Fences::default()),
			"was here"
		);
		assert_eq!(
			super::strip("it wasn't N  v  l  i  g  h  t", &mut Fences::default()),
			"it wasn't"
		);
	}

	/// A URL closes its path with a slash, which is not the sentence end the
	/// file-name guard waits for; the address is still a domain, unlike the
	/// colon that makes `focusboost.sh:` a line of the story.
	#[aidoku_test]
	fn a_url_path_slash_does_not_hide_the_domain() {
		let cleaned = super::strip(
			"Read more at https://freweovel.co/.",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "");
	}

	/// The credit after a quoted line is read with the quote: the quote is
	/// prose, so it stays, and the address takes the sentence that holds it.
	#[aidoku_test]
	fn a_quoted_line_before_a_domain_keeps_the_quote() {
		let cleaned = super::strip(
			"\"Why do you keep asking me that? You know my answer already, just sit back and relax.\" freewёbnoνel.com",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "\"Why do you keep asking me that?");
	}

	/// A quoted line that ends its sentence before the address is the whole
	/// sentence the address takes.
	#[aidoku_test]
	fn a_quoted_line_ending_before_a_domain_takes_the_whole_sentence() {
		let cleaned = super::strip(
			"\"Anyway, at the very least you don't only have bad memories living in Gehenna, huh?\" freewebnøvel.com",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "");
	}

	/// A short quoted line beside an address keeps the quote it holds.
	#[aidoku_test]
	fn a_short_quoted_line_before_a_domain_keeps_the_quote() {
		let cleaned = super::strip(
			"\"Why not give it a shot? I'll keep an eye on her.\" freewebnσvel.cøm",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "\"Why not give it a shot?");
	}

	/// A URL path may end in a dot that is not the extension: the guard has to
	/// read the address before it reads the file name.
	#[aidoku_test]
	fn a_url_path_does_not_hide_the_domain() {
		let cleaned = super::strip(
			"Read more at https://freweovel.co/chapter-1.",
			&mut Fences::default(),
		);
		assert_eq!(cleaned, "");
	}
}
