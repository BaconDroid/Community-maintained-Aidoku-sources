use aidoku::alloc::{String, Vec};

// Every pair of the prose blocks: Basic Latin, Latin-1 Supplement and General
// Punctuation. Each entry has two different marks, so no mark is read on one
// side alone; the low and high-reversed quotation marks share the closer of the
// plain pair they are typographic variants of.
// Every pair of the prose blocks - Basic Latin, Latin-1 Supplement, Latin
// Extended-A/B and General Punctuation - whose two marks differ and neither of
// which can stand alone in normal text. The quotation marks go: a quote opens
// and closes on its own, and the corpus shows each of them without its partner
// or written between two letters. What is left are the brackets.
const PAIRS: &[(char, char)] = &[
	('(', ')'),
	('[', ']'),
	('{', '}'),
	('\u{00AB}', '\u{00BB}'),
	('\u{201E}', '\u{201D}'),
	('\u{201F}', '\u{201D}'),
	('\u{2039}', '\u{203A}'),
	('\u{2045}', '\u{2046}'),
];

// The marks of the three prose blocks that end a sentence. Every other
// punctuation mark of those blocks can stand inside normal prose, so it does
// not end one: the inverted marks open a sentence, the leaders, the primes and
// the bullets never close one, and the comma, the colon and the semicolon
// continue one.
const SENTENCE_ENDS: &[char] = &[
	'.', '!', '?', '\u{203C}', '\u{203D}', '\u{2047}', '\u{2048}', '\u{2049}',
];

const MIN_LETTERS: usize = 3;
const MIN_SEPARATORS: usize = 3;

const MIN_SIDE: usize = 3;
const MIN_DOMAIN: usize = 6;

const MIN_FOREIGN: usize = 3;

fn pair_close(open: char) -> Option<char> {
	PAIRS.iter().find(|pair| pair.0 == open).map(|pair| pair.1)
}

fn pair_open(close: char) -> Option<char> {
	PAIRS.iter().find(|pair| pair.1 == close).map(|pair| pair.0)
}

fn is_pair_mark(ch: char) -> bool {
	pair_open(ch).is_some() || pair_close(ch).is_some()
}

fn is_mark(ch: char) -> bool {
	!ch.is_alphanumeric()
}

fn is_sentence_end(ch: char) -> bool {
	SENTENCE_ENDS.contains(&ch)
}

// A quote that closes speech: a credit glued after one belongs to the tail,
// not to the quoted sentence.
fn is_closer_quote(ch: char) -> bool {
	matches!(
		ch,
		'"' | '\'' | '\u{2019}' | '\u{201D}' | '\u{00BB}' | '\u{203A}' | '\u{2046}'
	)
}

// A sentence end closes a sentence when a space follows it, so a dot inside a
// number or before a quote of the same sentence is text.
fn closes_sentence(text: &[char], at: usize) -> bool {
	is_sentence_end(text[at]) && text.get(at + 1).is_some_and(|ch| ch.is_whitespace())
}

fn scan_close(text: &[char], open_at: usize) -> Option<usize> {
	let open = *text.get(open_at)?;
	let close = pair_close(open)?;
	let mut depth = 0usize;
	for (at, ch) in text.iter().enumerate().skip(open_at) {
		if *ch == open {
			depth += 1;
		} else if *ch == close {
			depth -= 1;
			if depth == 0 {
				return Some(at);
			}
		}
	}
	None
}

fn scan_open(text: &[char], close_at: usize) -> Option<usize> {
	let close = *text.get(close_at)?;
	let mut depth = 0usize;
	for at in (0..=close_at).rev() {
		if text[at] == close {
			depth += 1;
		} else if pair_close(text[at]) == Some(close) {
			depth -= 1;
			if depth == 0 {
				return Some(at);
			}
		}
	}
	None
}

// A pair holding no letter is text and stays: an empty group is not a
// watermark.
fn pair_of(text: &[char], start: usize, end: usize) -> Option<(usize, usize)> {
	let mut found: Vec<(usize, usize)> = Vec::new();
	let mut stack: Vec<usize> = Vec::new();
	for (at, ch) in text.iter().enumerate() {
		if pair_close(*ch).is_some() {
			stack.push(at);
			continue;
		}
		let Some(&open) = stack.last() else { continue };
		if pair_close(text[open]) != Some(*ch) {
			continue;
		}
		stack.pop();
		if open < start && at >= end {
			found.push((open, at));
		}
	}
	// Walk left from the run's start through every non-alphanumeric
	// character: the marks the run wore. A pair mark met on the way opens
	// the pair that sits beside the run; an alphanumeric character, which
	// the run did not wear, ends the walk, and so does a sentence end: a
	// pair past it belongs to the next sentence.
	let mut before = start;
	while before > 0 {
		let ch = text[before - 1];
		if ch.is_alphanumeric() || is_sentence_end(ch) {
			break;
		}
		before -= 1;
		if pair_open(ch).is_some()
			&& let Some(open) = scan_open(text, before)
		{
			found.push((open, before));
		}
	}
	// Walk right from the run's end, same rule.
	let mut after = end;
	while after < text.len() {
		let ch = text[after];
		if ch.is_alphanumeric() || is_sentence_end(ch) {
			break;
		}
		if pair_close(ch).is_some()
			&& let Some(close) = scan_close(text, after)
		{
			found.push((after, close));
		}
		after += 1;
	}
	found
		.into_iter()
		.filter(|(open, close)| text[open + 1..*close].iter().any(|ch| ch.is_alphabetic()))
		.max_by_key(|(open, close)| close - open)
}

fn carried(text: &[char], start: usize, end: usize) -> (usize, usize) {
	let mut left = start;
	while left > 0 && is_mark(text[left - 1]) {
		left -= 1;
	}
	let mut right = end;
	while right < text.len() && is_mark(text[right]) {
		right += 1;
	}
	(left, right)
}

fn squash(text: &mut Vec<char>, at: usize) -> usize {
	let mut left = at;
	while left > 0 && text[left - 1].is_whitespace() {
		left -= 1;
	}
	let mut right = at;
	while right < text.len() && text[right].is_whitespace() {
		right += 1;
	}
	let join = left > 0 && right < text.len();
	text.drain(left..right);
	if join {
		text.insert(left, ' ');
		return left + 1;
	}
	left
}

// Equal removals: one non alphanumeric per turn and per side, the ones nearest
// the letters first, spaces stepped over and never counted, so a mark with no
// counterpart on the other side belongs to the text.
fn spelled_span(text: &[char], start: usize, end: usize) -> (usize, usize) {
	let (left, right) = carried(text, start, end);
	let left_marks: Vec<usize> = (left..start)
		.filter(|at| !text[*at].is_whitespace())
		.collect();
	let right_marks: Vec<usize> = (end..right)
		.filter(|at| !text[*at].is_whitespace())
		.collect();
	// Take one mark from each side per turn. If one side runs out, take the
	// rest from the other side: the word wore those marks and they go with it.
	let turns = left_marks.len().min(right_marks.len());
	let from = if turns > 0 {
		left_marks[left_marks.len() - turns]
	} else {
		start
	};
	let to = if turns > 0 {
		right_marks[turns - 1] + 1
	} else {
		end
	};
	// If one side had marks and the other didn't, take the marks on the side
	// that had them.
	if left_marks.is_empty() && !right_marks.is_empty() {
		return (start, right_marks[right_marks.len() - 1] + 1);
	}
	if right_marks.is_empty() && !left_marks.is_empty() {
		return (left_marks[0], end);
	}
	(from, to)
}

fn spelled_word(text: &[char], at: usize) -> Option<(usize, usize)> {
	if !text.get(at).is_some_and(|ch| ch.is_alphabetic()) {
		return None;
	}
	if at > 0 && text[at - 1].is_alphanumeric() {
		return None;
	}
	if at > 1 && matches!(text[at - 1], '\'' | '\u{2019}') && text[at - 2].is_alphabetic() {
		return None;
	}
	let mut letters = 0usize;
	let mut separators = 0usize;
	let mut blank_gap: Option<bool> = None;
	let mut cursor = at;
	let mut end = at;
	while let Some(ch) = text.get(cursor) {
		if !ch.is_alphabetic() {
			break;
		}
		if text
			.get(cursor + 1)
			.is_some_and(|next| next.is_alphanumeric())
		{
			break;
		}
		letters += 1;
		end = cursor + 1;
		let mut next = cursor + 1;
		while text.get(next).is_some_and(|ch| is_mark(*ch)) {
			next += 1;
		}
		if next == cursor + 1 || !text.get(next).is_some_and(|ch| ch.is_alphabetic()) {
			break;
		}
		// A bracket the run did not open ends it: the pair belongs to the text,
		// not to the spelling.
		if text[cursor + 1..next].iter().any(|ch| is_pair_mark(*ch)) {
			break;
		}
		// A gap that runs into a glued word belongs to the word, not to the
		// spelling: the next letter has to stand alone too.
		if text.get(next + 1).is_some_and(|ch| ch.is_alphanumeric()) {
			break;
		}
		// Two dots in a gap are glitch typography, not a separator: the
		// corpus spells in-fiction static as `L...o...s...` (Delve 266).
		if text[cursor + 1..next]
			.windows(2)
			.any(|pair| pair == ['.', '.'])
		{
			break;
		}
		// One gap width through the whole run: all blank or all not. A run that
		// mixes a sign with a space is prose the site did not spell.
		let blank = text[cursor + 1..next].iter().any(|ch| ch.is_whitespace());
		match blank_gap {
			None => blank_gap = Some(blank),
			Some(first) if first != blank => break,
			_ => {}
		}
		separators += next - (cursor + 1);
		cursor = next;
	}
	if letters < MIN_LETTERS || separators < MIN_SEPARATORS {
		return None;
	}
	// A run of one repeated letter or of vowels only is a stutter or an
	// enumeration, not a credit (corpus: `I- I- I`, `a, e, i, o, u`).
	let run: Vec<char> = text[at..end]
		.iter()
		.copied()
		.filter(|ch| ch.is_alphabetic())
		.collect();
	let stutter = run.iter().all(|ch| *ch == run[0]);
	let vowels = run
		.iter()
		.all(|ch| matches!(ch.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u'));
	(!(stutter || vowels)).then_some((at, end))
}

// The span a removal gives up, in one piece: the span its own rule drew -
// the marks a run wore, or a site's sentence - widened to the pair its
// ends reach, so the pair and the span leave together.
fn removal_span(text: &[char], start: usize, end: usize, base: (usize, usize)) -> (usize, usize) {
	match pair_of(text, start, end) {
		Some((open, close)) => (base.0.min(open), base.1.max(close + 1)),
		None => base,
	}
}

// The pairs that hold exactly one letter: those two marks are read as if they
// were not there, so a word the site broke up is the word again.
fn narrow_pairs(text: &[char]) -> Vec<(usize, usize)> {
	let mut stack: Vec<usize> = Vec::new();
	let mut found: Vec<(usize, usize)> = Vec::new();
	for (at, ch) in text.iter().enumerate() {
		if pair_close(*ch).is_some() {
			stack.push(at);
			continue;
		}
		let Some(&open) = stack.last() else { continue };
		if pair_close(text[open]) != Some(*ch) {
			continue;
		}
		stack.pop();
		let inside = &text[open + 1..at];
		if inside.len() == 1 && inside[0].is_alphabetic() {
			found.push((open, at));
		}
	}
	found
}

// The text with a pair mark that markdown escaped and the marks of
// `narrow_pairs` taken out, and the index each remaining character came from.
fn plain_view(text: &[char]) -> (Vec<char>, Vec<usize>) {
	// Markdown escapes a mark with a backslash, so the backslash is not part of
	// the text the rules read.
	let unescaped: Vec<usize> = (0..text.len())
		.filter(|at| {
			!(text[*at] == '\\' && text.get(at + 1).is_some_and(|ch| !ch.is_alphanumeric()))
		})
		.collect();
	let view: Vec<char> = unescaped.iter().map(|at| text[*at]).collect();
	let mut hidden = Vec::with_capacity(view.len());
	hidden.resize(view.len(), false);
	for at in narrow_pairs(&view)
		.into_iter()
		.flat_map(|(open, close)| [open, close])
	{
		hidden[at] = true;
	}
	let mut plain: Vec<char> = Vec::with_capacity(text.len());
	let mut map: Vec<usize> = Vec::with_capacity(text.len());
	for at in 0..view.len() {
		if hidden[at] {
			continue;
		}
		plain.push(view[at]);
		map.push(unescaped[at]);
	}
	(plain, map)
}

// The range a removal took in the plain view, read back in the text it came
// from: a pair the view skipped goes with the characters around it, and so
// does the backslash markdown put before a mark the rules read.
fn source_span(text: &[char], map: &[usize], from: usize, to: usize) -> (usize, usize) {
	let mut start = map.get(from).copied().unwrap_or(text.len());
	// A hidden pair mark wraps the first removed character: the view skipped
	// the marks, but the removal takes them with their letter.
	if start > 0
		&& pair_close(text[start - 1]).is_some()
		&& scan_close(text, start - 1).is_some_and(|close| close > start)
	{
		start -= 1;
	}
	if start > 0
		&& text[start - 1] == '\\'
		&& text.get(start).is_some_and(|ch| !ch.is_alphanumeric())
	{
		start -= 1;
	}
	let mut end = if to < map.len() { map[to] } else { text.len() };
	// The backslash that escapes the first retained character stays with it.
	if end > 0 && text[end - 1] == '\\' && text.get(end).is_some_and(|ch| !ch.is_alphanumeric()) {
		end -= 1;
	}
	(start, end)
}

/// A word with at least MIN_FOREIGN letters outside the prose blocks.
fn foreign_word(text: &[char], at: usize) -> Option<(usize, usize)> {
	if at > 0 && text[at - 1].is_alphanumeric() {
		return None;
	}
	let mut end = at;
	while end < text.len() && text[end].is_alphanumeric() {
		end += 1;
	}
	if end == at {
		return None;
	}
	let foreign = text[at..end]
		.iter()
		.filter(|ch| ch.is_alphabetic() && !is_prose(**ch))
		.count();
	(foreign >= MIN_FOREIGN).then_some((at, end))
}

fn is_prose(ch: char) -> bool {
	let c = u32::from(ch);
	ch.is_whitespace()
		|| (0x0000..=0x007F).contains(&c)
		|| (0x0080..=0x00FF).contains(&c)
		|| (0x0100..=0x024F).contains(&c)
		|| (0x2000..=0x206F).contains(&c)
}

// One removal loop for the three rules: `find` returns the occurrence in the
// plain view, `base` draws the span it gives up, and the shared tail - map
// back to the source, drain, squash, take a pair beside the removal point
// unless a sentence end went with it - runs the same for every rule.
fn strip_with(
	line: &str,
	find: impl Fn(&[char]) -> Option<(usize, usize)>,
	base: impl Fn(&[char], usize, usize) -> (usize, usize),
) -> String {
	let mut text: Vec<char> = line.chars().collect();
	loop {
		let (plain, map) = plain_view(&text);
		let Some((start, end)) = find(&plain) else {
			break;
		};
		let (from, to) = removal_span(&plain, start, end, base(&plain, start, end));
		let (from, to) = source_span(&text, &map, from, to);
		if to <= from {
			break;
		}
		let last = text[to - 1];
		text.drain(from..to);
		let resume = squash(&mut text, from);
		// A pair past a sentence end the removal took belongs to the next
		// sentence: it was never "beside" the run.
		if is_sentence_end(last) {
			continue;
		}
		// A pair beside the removal point goes with it: the word wore marks
		// between it and the pair, so the pair was not "beside" until now.
		let Some(open) = (resume..text.len()).find(|&at| !text[at].is_whitespace()) else {
			continue;
		};
		if pair_close(text[open]).is_some()
			&& let Some(close) = scan_close(&text, open)
		{
			text.drain(open..=close);
			squash(&mut text, open);
		}
	}
	text.into_iter().collect()
}

fn strip_foreign(line: &str) -> String {
	strip_with(
		line,
		|plain| (0..plain.len()).find_map(|at| foreign_word(plain, at)),
		spelled_span,
	)
}

fn strip_spelled(line: &str) -> String {
	strip_with(
		line,
		|plain| (0..plain.len()).find_map(|at| spelled_word(plain, at)),
		spelled_span,
	)
}

// An uppercase letter after the dot begins a sentence, it does not extend a
// name into an address. The label is read through the pairs the plain view
// took out, so a name the site broke up still names its address.
// The address is read with every parenthesis left out, so a name the site broke
// up with a pair still names it: `free(w)ebnovel(.)com` is `freewebnovel.com`.
pub fn first_site(text: &[char]) -> Option<(usize, usize)> {
	let kept: Vec<usize> = (0..text.len())
		.filter(|at| {
			let ch = text[*at];
			let escaped =
				ch == '\\' && text.get(at + 1).is_some_and(|next| !next.is_alphanumeric());
			!escaped && !matches!(ch, '(' | ')')
		})
		.collect();
	let view: Vec<char> = kept.iter().map(|at| text[*at]).collect();
	let (v_start, v_end) = (0..view.len()).find_map(|at| dot_site(&view, at))?;
	let start = kept[v_start];
	// The span ends after the last character the scan matched: a paren the
	// view stepped over stays outside it, so a pair around the name is read.
	let end = kept[v_end - 1] + 1;
	Some((start, end))
}

fn dot_site(view: &[char], dot: usize) -> Option<(usize, usize)> {
	if view.get(dot) != Some(&'.') {
		return None;
	}
	let mut start = dot;
	while start > 0 {
		let ch = view[start - 1];
		if ch.is_whitespace() || ch == '.' {
			break;
		}
		start -= 1;
	}
	// The domain is the whole token left of the dot, not just its last word
	// of letters: that keeps `novel-fire.net` and the `૦`-split freewebnovel
	// variants the corpus carries, while `Rain.exe` falls below MIN_DOMAIN
	// and ellipsis prose (`I...don't...hmm`) fails the character check.
	let domain = &view[start..dot];
	if domain.len() < MIN_DOMAIN
		|| domain.iter().filter(|ch| ch.is_alphabetic()).count() < MIN_SIDE
		|| !domain
			.iter()
			.all(|ch| ch.is_alphanumeric() || matches!(ch, '-' | '\\'))
	{
		return None;
	}
	let mut first_at = dot + 1;
	while matches!(view.get(first_at), Some('(') | Some(')') | Some('\\')) {
		first_at += 1;
	}
	let first = *view.get(first_at)?;
	if !first.is_alphabetic() || !first.is_lowercase() {
		return None;
	}
	let mut end = first_at + 1;
	while end < view.len() && (view[end].is_alphanumeric() || matches!(view[end], '(' | ')' | '\\'))
	{
		end += 1;
	}
	// trim trailing ( ) and backslash so the span covers only the name
	while end > first_at && matches!(view[end - 1], '(' | ')' | '\\') {
		end -= 1;
	}
	(end - first_at >= MIN_SIDE).then_some((start, end))
}

fn sentence_span(text: &[char], at: usize) -> (usize, usize) {
	let mut start = 0;
	for candidate in (0..at).rev() {
		if closes_sentence(text, candidate) {
			start = candidate + 1;
			while start < text.len() && text[start].is_whitespace() {
				start += 1;
			}
			break;
		}
	}
	let end = (at..text.len())
		.find(|candidate| closes_sentence(text, *candidate))
		.unwrap_or(text.len() - 1);
	(start, end)
}

fn strip_site(line: &str) -> String {
	strip_with(line, first_site, |plain, start, _| {
		let (from, to) = sentence_span(plain, start);
		// A credit glued after a closing quote is a tail on the speech, not
		// part of it: the removal starts at the site, the dialogue stays.
		let before = plain[..start]
			.iter()
			.rev()
			.find(|ch| !ch.is_whitespace())
			.copied();
		if before.is_some_and(is_closer_quote) {
			(start, to + 1)
		} else {
			(from, to + 1)
		}
	})
}

/// The fence a document is inside: the marker of the run that opened it,
/// and how wide that run was. It belongs to the document, not to a block:
/// a fence runs across the paragraphs, so one value is stepped by every
/// block in the order the blocks were read.
#[derive(Default)]
pub struct Fences {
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
	pub fn step(&mut self, line: &str) -> bool {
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

pub fn strip(block: &str, fences: &mut Fences) -> String {
	let lines: Vec<&str> = block.lines().collect();
	let mut kept: Vec<String> = Vec::new();
	for (at, line) in lines.iter().enumerate() {
		if fences.step(line) {
			kept.push((*line).into());
			continue;
		}
		// A blockquote marker opens the line: the rules clean the body.
		let marks = line.chars().take_while(|&ch| ch == '>').count();
		let spaces = line.chars().skip(marks).take_while(|&ch| ch == ' ').count();
		let (marker, body) = line.split_at(marks + spaces);
		let cleaned = strip_foreign(&strip_spelled(&strip_site(body)));
		if cleaned == body {
			kept.push((*line).into());
			continue;
		}
		let mut cleaned = String::from(cleaned.trim());
		if cleaned.is_empty() {
			continue;
		}
		// The two spaces that made the newline a hard break go back when
		// another line follows.
		if line.ends_with("  ") && at + 1 < lines.len() {
			cleaned.push_str("  ");
		}
		let mut joined = String::from(marker);
		joined.push_str(&cleaned);
		kept.push(joined);
	}
	kept.join("\n").trim_end().into()
}

#[cfg(test)]
mod tests {
	use super::{Fences, PAIRS, SENTENCE_ENDS, pair_close, strip as strip_document};
	use aidoku::alloc::String;
	use aidoku_test::aidoku_test;

	fn strip(line: &str) -> String {
		strip_document(line, &mut Fences::default())
	}

	#[aidoku_test]
	fn a_spelled_credit_goes_in_every_corpus_style() {
		assert_eq!(
			strip("Even {N*o*v*e*l*i*g*h*t} Punchnoi failed to keep up."),
			"Even Punchnoi failed to keep up."
		);
		assert_eq!(
			strip("Look. [N O V E L I G H T] Even the maids looked."),
			"Look. Even the maids looked."
		);
		assert_eq!(
			strip("I could /N_o_v_e_l_i_g_h_t/ see all of the water."),
			"I could see all of the water."
		);
		assert_eq!(
			strip("Stella had <<N.o.v.e.l.i.g.h.t>> mine."),
			"Stella had mine."
		);
	}

	#[aidoku_test]
	fn the_floor_is_three_letters_and_three_separators() {
		assert_eq!(strip("He kept [f-r-e-e] as is"), "He kept as is");
		assert_eq!(strip("He kept [f-r-e] as is"), "He kept [f-r-e] as is");
		assert_eq!(strip("He kept [f-r e] as is"), "He kept [f-r e] as is");
		assert_eq!(strip("I a m h"), "");
		assert_eq!(strip("I a m"), "I a m");
	}

	#[aidoku_test]
	fn the_pair_goes_whether_it_wraps_or_sits_beside() {
		assert_eq!(strip("(f-r-e-e) here"), "here");
		assert_eq!(strip("He said (f-r-e-e) loudly"), "He said loudly");
		assert_eq!(strip("(note) f-r-e-e here"), "here");
		assert_eq!(strip("f-r-e-e (note) here"), "here");
		assert_eq!(strip("\u{AB}f-r-e-e\u{BB} here"), "here");
		assert_eq!(strip("\u{201C}f-r-e-e\u{201D} here"), "here");
		assert_eq!(strip("\u{2045}f-r-e-e\u{2046} here"), "here");
	}

	#[aidoku_test]
	fn the_pair_worn_between_the_marks_leaves_with_the_run() {
		assert_eq!(
			strip("Yeah, * Nоvеlігһt * (Official version) there was no other way..."),
			"Yeah there was no other way..."
		);
		assert_eq!(
			strip(
				r#"Yeah\, * Nоvеlігһt * \(Official version\) there was no other way to describe it\."#
			),
			r#"Yeah there was no other way to describe it\."#
		);
		assert_eq!(strip("X, (f-r-e-e) * here"), "X here");
	}

	#[aidoku_test]
	fn a_pair_holding_no_letter_is_text() {
		assert_eq!(strip("Your Contribution: <>"), "Your Contribution: <>");
		assert_eq!(
			strip("The title (99) continues"),
			"The title (99) continues"
		);
	}

	#[aidoku_test]
	fn prose_a_stat_line_and_a_translator_tag_stay() {
		assert_eq!(
			strip("He kept five of them as is"),
			"He kept five of them as is"
		);
		assert_eq!(
			strip("Strength: 3.8 -> 3.9 (+0.1)"),
			"Strength: 3.8 -> 3.9 (+0.1)"
		);
		assert_eq!(
			strip("[T/N: Great Hall -> Temple]"),
			"[T/N: Great Hall -> Temple]"
		);
	}

	#[aidoku_test]
	fn a_contraction_keeps_its_apostrophe() {
		assert_eq!(
			strip("it wasn't \u{B0}* N  v  l  i  g  h  t *\u{B0} normal"),
			"it wasn't normal"
		);
	}

	#[aidoku_test]
	fn the_run_needs_no_marks_around_it() {
		assert_eq!(
			strip("it wasn't N  v  l  i  g  h  t normal"),
			"it wasn't normal"
		);
		assert_eq!(strip("N  v  l  i  g  h  t was here"), "was here");
		assert_eq!(strip("it wasn't N  v  l  i  g  h  t"), "it wasn't");
	}

	#[aidoku_test]
	fn a_gap_that_runs_into_a_word_is_not_a_spelling() {
		assert_eq!(strip("a-b-c-dog"), "a-b-c-dog");
		assert_eq!(strip("a-b-c-d"), "");
	}

	#[aidoku_test]
	fn the_pair_marks_go_with_the_letter_they_wrapped() {
		assert_eq!(strip("(f)-r-e-e here"), "here");
		assert_eq!(strip("(a) (b) N  v  l  i  g  h  t here"), "here");
	}

	#[aidoku_test]
	fn an_escape_stays_with_the_mark_it_protects() {
		assert_eq!(strip("X /f-r-e-e/\\*italic*"), "X \\*italic*");
	}

	#[aidoku_test]
	fn the_url_span_stops_at_the_last_url_character() {
		assert_eq!(
			strip("Before. (A note. Read frewebnovel.com). After."),
			"Before. After."
		);
	}

	#[aidoku_test]
	fn a_domain_shorter_than_six_is_not_a_site() {
		let line = "That wasn't what had made Rain\\.exe crash\\.";
		assert_eq!(strip(line), line);
		assert_eq!(strip("See novel-fire.xyz for more."), "");
	}

	#[aidoku_test]
	fn a_stutter_and_a_vowel_list_stay_text() {
		let stutter = "\"Uhh... Miss Witch\\, I\\- I\\- I think you've been mistaken...\\. Here\\, I even have the warranty I got from 'Zemernai'...\"";
		assert_eq!(strip(stutter), stutter);
		let vowels = " Her lips quivered\\, forming silent a\\, e\\, i\\, o\\, u's\\, as if she couldn't decide what to say next\\.";
		assert_eq!(strip(vowels), vowels);
	}

	#[aidoku_test]
	fn a_dotted_glitch_line_is_not_a_spelling() {
		let glitch = " L\\.\\.\\.o\\.\\.\\.s\\.\\.\\.i\\.\\.\\.n\\.\\.\\.g\\.\\.\\.\\.\\.\\.c\\.\\.\\.o\\.\\.\\.n\\.\\.\\.n\\.\\.\\.e\\.\\.\\.c\\.\\.\\.t\\.\\.\\.i\\.\\.\\.o\\.\\.\\.n";
		assert_eq!(strip(glitch), glitch);
	}

	#[aidoku_test]
	fn a_quote_keeps_its_marker_when_the_body_survives() {
		assert_eq!(
			strip("> Read freweovel.com now. The gate opened."),
			"> The gate opened."
		);
		assert_eq!(strip("> Read freweovel.com now."), "");
	}

	#[aidoku_test]
	fn a_hard_break_survives_an_edited_line() {
		assert_eq!(
			strip("Read freweovel.com now. The gate opened.  \nShe ran."),
			"The gate opened.  \nShe ran."
		);
	}

	#[aidoku_test]
	fn the_pair_walk_stops_at_a_sentence_end() {
		assert_eq!(
			strip("X, f-r-e-e. (Another sentence) there was"),
			"X (Another sentence) there was"
		);
		assert_eq!(
			strip("(Previous note). f-r-e-e here"),
			"(Previous note here"
		);
	}

	#[aidoku_test]
	fn a_fence_keeps_its_lines_across_blocks() {
		let mut fences = Fences::default();
		assert_eq!(
			strip_document("```\necho ready", &mut fences),
			"```\necho ready"
		);
		assert_eq!(
			strip_document("curl https://example.com\n```", &mut fences),
			"curl https://example.com\n```"
		);
		assert_eq!(
			strip_document("See frewebnovel.com for more.", &mut fences),
			""
		);
	}

	#[aidoku_test]
	fn a_site_name_takes_its_sentence() {
		assert_eq!(
			strip("The source of this content is frewebnovel.com\\."),
			""
		);
		assert_eq!(strip("See novel-fire.xyz for more."), "");
		assert_eq!(strip("The source is freweovel.co\u{271}."), "");
		assert_eq!(
			strip("He waited. The source of this content is frewebnovel.com."),
			"He waited."
		);
	}

	#[aidoku_test]
	fn a_credit_glued_after_a_quote_leaves_the_dialogue() {
		assert_eq!(
			strip("\"Anyway, huh?\" freewebnovel.com"),
			"\"Anyway, huh?\""
		);
		assert_eq!(
			strip("He said \u{201C}wait.\u{201D} freewebnovel.com"),
			"He said \u{201C}wait.\u{201D}"
		);
		assert_eq!(strip("He said 'go' freewebnovel.com now."), "He said 'go'");
	}

	#[aidoku_test]
	fn a_site_takes_its_sentence_whether_a_pair_sits_beside_it() {
		assert_eq!(strip("See novel-fire.xyz (mirror) now."), "");
		assert_eq!(
			strip("He waited. The source is frewebnovel.com (mirror) now."),
			"He waited."
		);
	}

	#[aidoku_test]
	fn a_name_that_is_not_an_address_stays() {
		let capital = "the implications of the offer.His gut told him";
		assert_eq!(strip(capital), capital);
		let short = "See a.xyz for more of the story";
		assert_eq!(strip(short), short);
		let three = "See ab.cd for more of the story";
		assert_eq!(strip(three), three);
	}

	#[aidoku_test]
	fn a_pair_around_one_character_is_read_as_if_it_were_not_there() {
		assert_eq!(
			strip("The source of this content is fre(e)webnovel.com"),
			""
		);
		assert_eq!(strip("This chapter is updated by f(r)eewebn(o)vel.com"), "");
		assert_eq!(strip("New chapters on free(w)ebnovel(.)com"), "");
		assert_eq!(strip("Read at \\(f\\)re\u{1D486}web\\(n\\)ovel\\.com"), "");
	}

	#[aidoku_test]
	fn a_pair_holding_a_word_is_not_read_through() {
		let line = "The source is fre(ew)ebnovel";
		assert_eq!(strip(line), line);
	}

	#[aidoku_test]
	fn prose_around_a_name_keeps_its_own_sentences() {
		assert_eq!(
			strip("Caf\u{E9} \u{201C}wait\u{2026}\u{201D} \u{2014} it\u{2019}s fine"),
			"Caf\u{E9} \u{201C}wait\u{2026}\u{201D} \u{2014} it\u{2019}s fine"
		);
	}

	#[aidoku_test]
	fn every_pair_has_two_distinct_marks() {
		for (open, close) in PAIRS {
			assert_ne!(open, close, "a pair reads one mark on both sides");
			assert_eq!(pair_close(*open), Some(*close));
		}
	}

	#[aidoku_test]
	fn the_sentence_ends_are_the_marks_that_close_one() {
		for mark in [
			'.', '!', '?', '\u{203C}', '\u{203D}', '\u{2047}', '\u{2048}', '\u{2049}',
		] {
			assert!(
				SENTENCE_ENDS.contains(&mark),
				"U+{:04X} closes a sentence",
				u32::from(mark)
			);
		}
		for mark in [
			',', ':', ';', '\u{00A1}', '\u{00BF}', '\u{2014}', '\u{2016}', '\u{2024}', '\u{2025}',
			'\u{2026}', '\u{2032}', '\u{2043}', '\u{2053}',
		] {
			assert!(
				!SENTENCE_ENDS.contains(&mark),
				"U+{:04X} can stand inside prose",
				u32::from(mark)
			);
		}
	}
}
