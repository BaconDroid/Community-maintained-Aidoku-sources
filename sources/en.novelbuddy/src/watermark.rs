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
//!    and four letters and four separators at the least. It only counts with
//!    a mark on each side; the gap it leaves snaps to one space or a step of
//!    four, so indentation keeps its rung;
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
//! `without_dead_pairs` takes a note the site hangs on the signs beside a
//! bracket group - a sign beside names it, and a letter inside makes it
//! words; a URL in the content takes the group; and a foreign letter
//! takes it whole, parentheses included. `sentences` cuts what is left into
//! sentences, so a credit can go without the sentence beside it; and
//! `clean_credit_sentence` takes a credit that spells itself in one word,
//! mark by mark.
//!
//! Two constraints come from the corpus and look like bugs otherwise. An
//! extension of two characters is a file name in the corpus, so
//! `focusboost.sh:` in a script log stays a line of the story and three
//! characters set the threshold; and the credit styles its own letters, so
//! a look-alike in the extension counts as one and still names the address.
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

const SPELLED_MIN_LETTERS: usize = 4;
const SPELLED_MIN_SEPARATORS: usize = 4;

const QUOTES: &[char] = &[
	'"', '\'', '\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}', '\u{AB}', '\u{BB}', '\u{2039}',
	'\u{203A}',
];

const SENTENCE_ENDS: &[char] = &[
	'.', '!', '?', '\u{2026}', '\u{203C}', '\u{203D}', '\u{2047}', '\u{2048}', '\u{2049}',
];

/// The punctuation a sentence keeps between its ends: a pause, not a stop. The
/// credit reads it as prose, so it comes back with the sentence instead of
/// leaving with the marks.
const SENTENCE_PAUSES: &[char] = &[',', ';', ':'];

/// A line break ends a line, so it never separates two words.
const LINE_BREAKS: &[char] = &['\n', '\r'];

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

/// True when the word carries anything the prose blocks do not hold: a sign or
/// a letter from another script.
fn is_noisy(text: impl IntoIterator<Item = char>) -> bool {
	text.into_iter().any(|ch| !is_prose_char(ch))
}

fn is_separator(ch: char) -> bool {
	!ch.is_alphanumeric() && !LINE_BREAKS.contains(&ch)
}

fn is_quote(ch: char) -> bool {
	QUOTES.contains(&ch)
}

fn pair_close(open: char) -> Option<char> {
	PAIRS.iter().find(|pair| pair.0 == open).map(|pair| pair.1)
}

fn matching_opener(close: char) -> Option<char> {
	PAIRS.iter().find(|pair| pair.1 == close).map(|pair| pair.0)
}

/// The other half of a quotation mark: an ASCII quote closes on itself, every
/// other quote takes its counterpart from `PAIRS`. The direction matters: an
/// opener is paired with its closer, a closer with its opener, and the two
/// answers differ for `\u{201C}` or `\u{AB}`.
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

/// How many bytes the leading run of signs takes.
fn leading_sign_len(text: &str) -> usize {
	text.len() - text.trim_start_matches(is_sign).len()
}

/// Where the trailing run of signs starts.
fn trailing_sign_start(text: &str) -> usize {
	text.trim_end_matches(is_sign).len()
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
	if start > 1 && is_quote(text[start - 1]) && text[start - 2].is_alphabetic() {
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
		// A credit wears marks on both sides of the letters it spells. Without a
		// mark on each side, the run is prose that happens to hold separators.
		if left == 0 || right == 0 {
			output.push(text[index]);
			index += 1;
			continue;
		}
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

fn without_dead_pairs(line: &str) -> String {
	let mut text: Vec<char> = line.chars().collect();
	loop {
		// Every open pair, matched by a stack so mixed and nested brackets line
		// up with their own closer.
		let mut stack: Vec<usize> = Vec::new();
		let mut pairs: Vec<(usize, usize)> = Vec::new();
		for (at, ch) in text.iter().enumerate() {
			if is_quote(*ch) {
				continue;
			}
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
			let beside = (left > 0 && is_sign(text[left - 1]))
				|| (right < text.len() && is_sign(text[right]));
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

/// A quote may front the marks of a dialogue line: it is set aside so the marks
/// are still read as the opener, then put back in front of the result.
fn dialogue_line(line: &str) -> String {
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
		return out;
	}
	let mut out = String::from(quote);
	out.push_str(rest);
	out
}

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
	(!inner.is_empty()).then(|| String::from(inner))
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
			&& chars[at + 2..]
				.iter()
				.take_while(|ch| ch.is_alphanumeric())
				.count() >= 2
	})
}

/// A label of a domain: letters, digits and hyphens, as in `novel-fire`.
fn is_domain_char(ch: char) -> bool {
	ch.is_alphanumeric() || ch == '-'
}

/// The closer of a bracket, never of a quote: a quoted line is speech to keep,
/// and the dead-pair rule reads the same distinction from the same list.
fn bracket_close(open: char) -> Option<char> {
	if is_quote(open) {
		return None;
	}
	pair_close(open)
}
fn matching_pair_index(
	chars: &[char],
	indices: impl Iterator<Item = usize>,
	first: char,
	second: char,
) -> Option<usize> {
	let mut depth = 0usize;
	for index in indices {
		if chars[index] == first {
			depth += 1;
		} else if chars[index] == second {
			depth = depth.saturating_sub(1);
			if depth == 0 {
				return Some(index);
			}
		}
	}
	None
}
/// The bracket group that touches a token holding a letter from another script:
/// after it, before it, or glued to it. A credit often names itself again in
/// that bracket, and the words there are prose, so the word-by-word pass would
/// keep them and leave a fragment behind.
fn touching_bracket(chars: &[char]) -> Option<(usize, usize)> {
	let mut at = 0;
	while at < chars.len() {
		if chars[at].is_whitespace() {
			at += 1;
			continue;
		}
		let start = at;
		while at < chars.len() && !chars[at].is_whitespace() && bracket_close(chars[at]).is_none() {
			at += 1;
		}
		if at == start {
			at += 1;
			continue;
		}
		if !chars[start..at].iter().copied().any(is_foreign) {
			continue;
		}
		let mut probe = at;
		while probe < chars.len() && (chars[probe].is_whitespace() || is_sign(chars[probe])) {
			probe += 1;
		}
		// The scan stops at the end of the line: a bracket that is never closed
		// answers "no pair" instead of running past the slice.
		if let Some(open) = chars.get(probe).copied()
			&& let Some(close) = bracket_close(open)
			&& let Some(end) = matching_pair_index(chars, probe..chars.len(), open, close)
		{
			return Some((probe, end + 1));
		}
		let mut back = start;
		while back > 0 && (chars[back - 1].is_whitespace() || is_sign(chars[back - 1])) {
			back -= 1;
		}
		if back == 0 || !chars[back - 1].is_whitespace() {
			continue;
		}
		let closer = chars[back - 1];
		let Some(open) = matching_opener(closer) else {
			continue;
		};
		if let Some(start) = matching_pair_index(chars, (0..back).rev(), closer, open) {
			return Some((start, back));
		}
	}
	None
}

/// A single glyph between parentheses is the text quoting a character, not a
/// credit spelling itself, so the word keeps its shape.
fn holds_quoted_symbol(word: &str) -> bool {
	let chars: Vec<char> = word.chars().collect();
	chars.iter().enumerate().any(|(at, ch)| {
		bracket_close(*ch).is_some_and(|close| {
			chars
				.get(at + 1)
				.is_some_and(|inner| !is_prose_char(*inner))
				&& chars.get(at + 2) == Some(&close)
		})
	})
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

/// A mark the credit puts around its word: neither a letter nor a digit, nor
/// the punctuation a sentence keeps.
fn is_credit_mark(ch: char) -> bool {
	!ch.is_alphanumeric() && !is_sentence_punctuation(ch)
}

/// What a sentence keeps: the marks that stop it and the marks that pause it.
fn is_sentence_punctuation(ch: char) -> bool {
	SENTENCE_ENDS.contains(&ch) || SENTENCE_PAUSES.contains(&ch)
}

/// A token that carries at least one credit mark and no letter or digit: `#`,
/// `***`, or a mark still holding the sentence's punctuation, as `#.` does.
/// A bare `,` or `.` is the sentence's, not the credit's.
fn is_mark_token(word: &str) -> bool {
	word.chars().all(|ch| !ch.is_alphanumeric()) && word.chars().any(is_credit_mark)
}

fn clean_credit_sentence(text: &str) -> Option<String> {
	// A sign is decoration: it goes and the word stays. A run of signs between
	// two letters becomes one space, so the words it separated stay two words.
	// A letter from another script is the credit's own spelling: the word goes.
	// A credit often names itself again in a bracket right after its own
	// spelling. The words there are prose, so they have to go before the
	// word-by-word pass decides to keep them.
	let mut text: Vec<char> = text.chars().collect();
	while let Some((start, end)) = touching_bracket(&text) {
		text.drain(start..end);
	}
	let text: String = text.into_iter().collect();
	let words = strip_marked_word(&text.split_whitespace().collect::<Vec<&str>>());
	let mut kept: Vec<String> = Vec::new();
	for word in &words {
		if holds_quoted_symbol(word) {
			kept.push(word.into());
			continue;
		}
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

fn clean_line(line: &str) -> Option<String> {
	let dialogue = dialogue_line(line);
	let cleaned = without_dead_pairs(&dialogue);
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
		if !is_noisy(sentence.chars()) {
			parts.push(sentence.into());
		} else if let Some(cleaned) = clean_credit_sentence(sentence) {
			parts.push(cleaned);
		}
	}
	(!parts.is_empty()).then(|| parts.join(" "))
}

/// Takes one block, not a document: the caller already split the text.
pub(crate) fn strip(block: &str) -> String {
	let mut kept: Vec<String> = Vec::new();
	for line in block.trim().lines() {
		if let Some(cleaned) = clean_line(&strip_injected(line)) {
			kept.push(cleaned);
		}
	}
	kept.join("\n").trim_end().into()
}

#[cfg(test)]
mod tests {
	use aidoku_test::aidoku_test;

	#[aidoku_test]
	fn an_unclosed_bracket_after_a_credit_does_not_panic() {
		let cleaned = super::strip("\u{444} (");
		assert!(!cleaned.contains('\u{444}'));
	}

	/// A file name is not a domain: `focusboost.sh: 600 points shifted` is a
	/// line of a script log, and the sentence around it is the story.
	#[aidoku_test]
	fn a_file_name_is_not_a_domain() {
		let cleaned = super::strip("focusboost.sh: 600 points shifted to Focus");
		assert_eq!(cleaned, "focusboost.sh: 600 points shifted to Focus");
	}

	/// The apostrophe of a contraction belongs to the word: the spelled credit
	/// that follows it must not swallow it.
	#[aidoku_test]
	fn a_contraction_keeps_its_apostrophe() {
		let cleaned = super::strip("it wasn't \u{b0}* N  v  l  i  g  h  t *\u{b0} normal");
		assert_eq!(cleaned, "it wasn't normal");
	}

	/// The credit styles the letters of its own extension: a look-alike is
	/// alphanumeric all the same, so the extension still names a domain.
	#[aidoku_test]
	fn a_styled_extension_still_names_a_domain() {
		let cleaned = super::strip("The source of this c\u{1d4f8}ntent is freweovel.co\u{271}.");
		assert_eq!(cleaned, "");
	}

	/// An extension names a domain from three letters on, anywhere in a line
	/// of the story.
	#[aidoku_test]
	fn a_three_letter_extension_is_a_domain() {
		let cleaned = super::strip("See novel-fire.xyz for more.");
		assert_eq!(cleaned, "");
	}

	/// The label may end on a letter the prose blocks do not hold: the dot
	/// still opens the extension.
	#[aidoku_test]
	fn a_label_ending_in_a_foreign_letter_is_a_domain() {
		let cleaned = super::strip(
			"Follow curr\u{1d4b6}nt nov\u{1d4b6}ls on f\u{027e}ewe\u{0251}n\u{04b3}ve\u{026d}.com.",
		);
		assert_eq!(cleaned, "");
	}

	/// A dot followed by a capital begins a sentence; it does not extend the
	/// word before it into a name.
	#[aidoku_test]
	fn a_capital_after_a_period_is_not_a_domain() {
		let line = "he was in a rush and had no idea of the implications of the offer.His gut told him not to go";
		assert_eq!(super::strip(line), line);
	}

	/// A label of one or two characters does not name a domain, whatever
	/// the extension after the dot says.
	#[aidoku_test]
	fn a_short_label_does_not_name_a_domain() {
		let line = "See a.xyz for more of the story";
		assert_eq!(super::strip(line), line);
	}

	/// A wrap on either edge of the word is still a broken word: the
	/// sentence goes with it.
	#[aidoku_test]
	fn a_wrap_on_a_word_edge_takes_the_sentence() {
		assert_eq!(super::strip("Read at (f)reewebnovel now"), "");
		assert_eq!(super::strip("Read at freewebnove(l) now"), "");
		assert_eq!(super::strip("Read at (f)reewebnove(l) now"), "");
	}

	/// A parenthesis standing alone between spaces is punctuation, not a
	/// word the site broke: the line stays.
	#[aidoku_test]
	fn a_detached_parenthesis_is_not_a_broken_word() {
		let line = "See (f) reewebnovel here";
		assert_eq!(super::strip(line), line);
	}

	/// The parentheses around one letter of the label do not hide the
	/// extension that follows it.
	#[aidoku_test]
	fn a_parenthesized_label_still_carries_its_extension() {
		let cleaned = super::strip("This chapter is updated by fr(e)ew\u{1d4b6}bn(o)vel.com");
		assert_eq!(cleaned, "");
	}

	/// The word a parenthesis broke takes its whole sentence; the parentheses
	/// themselves are prose and stay in the text.
	#[aidoku_test]
	fn a_broken_word_takes_the_sentence() {
		let cleaned = super::strip("The source of this content is fre(e)webnovel");
		assert_eq!(cleaned, "");
	}

	/// A parenthesis that holds no broken word is prose: the line comes back
	/// with it.
	#[aidoku_test]
	fn an_innocent_parenthesis_stays() {
		let line = "He said (hello there) softly";
		assert_eq!(super::strip(line), line);
	}

	/// A sequence of words in parentheses takes its sentence when one of the
	/// words inside is broken.
	#[aidoku_test]
	fn a_parenthesized_sequence_with_a_broken_word_takes_the_sentence() {
		let cleaned = super::strip("The site posted (read fre(e)webnovel here) daily");
		assert_eq!(cleaned, "");
	}

	/// A dot the site wrapped in parentheses still opens the extension.
	#[aidoku_test]
	fn a_wrapped_dot_still_opens_the_extension() {
		let cleaned = super::strip("New novel chapters are published on free(w)ebnovel(.)com");
		assert_eq!(cleaned, "");
	}

	/// The bracket rule keeps its reach on the brackets the parentheses pass
	/// does not touch.
	#[aidoku_test]
	fn a_square_bracketed_word_still_goes() {
		let cleaned = super::strip("The source is fr[e]webnovel.");
		assert_eq!(cleaned, "");
	}

	/// A wrap on the label's last letter sits between the word and the dot:
	/// the rule reads through the parentheses and the address opens.
	#[aidoku_test]
	fn a_wrap_before_the_dot_still_leaves_an_address() {
		let cleaned = super::strip("This chapter is updat\u{1d4b6}d by fre(e)webnov(l).com");
		assert_eq!(cleaned, "");
	}

	/// The credit spells itself letter by letter between marks: every style
	/// the corpus uses goes with the marks.
	#[aidoku_test]
	fn a_spelled_credit_goes_in_every_corpus_style() {
		assert_eq!(
			super::strip("Even {N*o*v*e*l*i*g*h*t} Punchnoi failed to keep up with her."),
			"Even Punchnoi failed to keep up with her."
		);
		assert_eq!(
			super::strip("Look. [N O V E L I G H T] Even the palace maids were looking at me."),
			"Look. Even the palace maids were looking at me."
		);
		assert_eq!(
			super::strip("I could /N_o_v_e_l_i_g_h_t/ see all of the water evaporate."),
			"I could see all of the water evaporate."
		);
		assert_eq!(
			super::strip("Stella voiced a thought similar to <<N.o.v.e.l.i.g.h.t>> mine."),
			"Stella voiced a thought similar to mine."
		);
	}

	/// A line of stats and a translator tag keep their separators: they are
	/// not a credit spelling itself.
	#[aidoku_test]
	fn stats_and_a_translator_tag_stay() {
		let stats = "Strength: 3.8 -> 3.9 (+0.1)";
		assert_eq!(super::strip(stats), stats);
		let tag = "[T/N: Great Hall -> Temple]";
		assert_eq!(super::strip(tag), tag);
	}

	/// A note the site hangs on the signs around its credit goes with the
	/// group, even though the words inside are prose.
	#[aidoku_test]
	fn a_note_on_the_signs_goes_with_its_group() {
		let cleaned = super::strip(
			"not only daring to oppose the absolute \u{2740} \u{2740} (Don\u{2019}t copy, read here) power of the Queen",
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
		);
		assert_eq!(cleaned, "I recognize myself, and that is enough");
	}

	/// A chapter number between title marks holds no letter: it stays, how
	/// many digits it carries.
	#[aidoku_test]
	fn a_chapter_number_between_signs_stays() {
		let cleaned = super::strip("The title \u{2726} (99) \u{2726} continues");
		assert_eq!(cleaned, "The title (99) continues");
	}

	/// A URL inside a bracket group is a word sequence, not a sentence: the
	/// group goes and the sentence stays around it.
	#[aidoku_test]
	fn a_url_inside_a_group_takes_the_group() {
		let cleaned = super::strip("He said (read freewebnovel.com now) loudly");
		assert_eq!(cleaned, "He said loudly");
	}

	/// The floor is four on each side: three letters with three separators
	/// is not a spelling.
	#[aidoku_test]
	fn three_letters_with_three_separators_stay() {
		let line = "He kept [f-r-e-e] as is";
		assert_eq!(super::strip(line), line);
	}

	/// An empty pair nobody emptied stays as it is.
	#[aidoku_test]
	fn an_empty_pair_is_left_alone() {
		let line = "Your Contribution: <>";
		assert_eq!(super::strip(line), line);
	}

	/// A group holding a foreign letter leaves whole, parentheses included:
	/// the word pass never gets to take the inside and leave a bracket.
	#[aidoku_test]
	fn a_group_with_a_foreign_letter_leaves_whole() {
		let cleaned = super::strip("He said (on N\u{43e}v\u{435}l\u{1d692}ght) now");
		assert_eq!(cleaned, "He said now");
	}
}
