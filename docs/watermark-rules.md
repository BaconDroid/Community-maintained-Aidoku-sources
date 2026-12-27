# Watermark rules - internal trace

Internal trace of the stable rule text, kept in the repo so the rules outlive
the threads that shaped them. **Never sent upstream**: upstream PRs carry only
`sources/en.chikari/` and `sources/en.novelbuddy/`, never this `docs/` folder.
The living specification is issue 63 (French) and the PR 58 body (English
mirror); this file is a snapshot of that text and should only move when the
rules themselves move. Volatile status (test counts, FP/FN tallies, review
history) lives there, not here.

---

The watermark detector for `en.chikari`, `en.novelbuddy` and (on this fork)
`en.novelarchive`, watermark-only: the three `watermark.rs` and `mtl.rs` copies
stay byte-identical; `en.chikari` and `en.novelbuddy` also share byte-identical
`markdown.rs`, while `en.novelarchive` keeps upstream's simpler converter.
Every rule is stated in this body, the French mirror of issue #63.

Four detections carry the pass, in this order: **URL**, **spelled credit**,
**foreign word**, **frame**. Each reads a run outward from its own ends and removes it in
one span: the rule's own base (the site's sentence, or the marks the run wore
beside itself), widened on both sides to the pair `pair_of()` finds - the
pair, the marks and the base leave together. After removing a word or
sentence, a pair beside the removal point goes with it too when the pair
holds a letter; a letterless pair is text and stays.

## Constants

```
const MIN_SIDE: usize = 3;         // rule 1: y, and minimum letters in the domain
const MIN_DOMAIN: usize = 6;       // rule 1: whole token before the dot
const MAX_EXT: usize = 8;          // rule 1: host extension ceiling

const MIN_LETTERS: usize = 3;      // rule 2
const MIN_SEPARATORS: usize = 3;   // rule 2
const MAX_SPELL_SPAN: usize = 512; // rule 2: run ceiling

const MIN_FOREIGN: usize = 3;      // rule 3
```

Rule 4 adds no numeric threshold: its condition is shape (a mixed word
or exotic marks), not a number. It does add one mark group beside the
existing `SENTENCE_ENDS`: `SENTENCE_MIDS`, listed and justified in its own
section below - the marks a sentence owns and a watermark frame never
uses.


## Prose blocks

| Block | Range |
|:--|:--|
| Basic Latin | `U+0000`–`U+007F` |
| Latin-1 Supplement | `U+0080`–`U+00FF` |
| Latin Extended-A/B | `U+0100`–`U+024F` |
| General Punctuation | `U+2000`–`U+206F` |

Latin Extended-A/B contains zero punctuation (0 non-letter characters). It is
listed so the scope is explicit.

## `PAIRS`

Every pair of marks in the prose blocks whose **two marks differ** and
**neither can stand alone** in normal text.

**Source.** The 20 `Ps`/`Pe`/`Pi`/`Pf` marks of the prose blocks give 12
candidate pairs. Those containing a standalone-capable mark are excluded.

**Standalone test.** A mark can stand alone if it appears between two letters
(apostrophe: `don't`, `l'armée`), or in a document where its partner never
appears.

**Result: 8 pairs kept, 4 excluded.** The excluded ones are the quotation
marks: a quote opens and closes on its own.

**`PAIRS` (8 pairs):**

```
( )        U+0028 / U+0029   left/right parenthesis
[ ]        U+005B / U+005D   left/right square bracket
{ }        U+007B / U+007D   left/right curly bracket
<< >>      U+00AB / U+00BB   left/right-pointing double angle quotation
" "        U+201E / U+201D   double low-9 quotation
" "        U+201F / U+201D   double high-reversed-9 quotation
< >        U+2039 / U+203A   single left/right-pointing angle quotation
[ ]        U+2045 / U+2046   left/right square bracket with quill
```

**Closer sharing.** Exactly one closer answers two openers: `"` U+201D
closes both `"` U+201E and `"` U+201F, typographic variants of the same
pair; every other closer has a single opener.

## `SENTENCE_ENDS`

Every character of the prose blocks that **can only appear at the end of a
sentence**, and nothing else. Any character that can also appear elsewhere in
normal prose is excluded.

**Source.** The 68 `Po` marks of the prose blocks. Those with the Unicode
`Sentence_Terminal` property are kept.

**Result: 8 kept, 60 excluded.**

**Kept (`Sentence_Terminal`):**

```
.    U+002E   full stop
!    U+0021   exclamation mark
?    U+003F   question mark
!!   U+203C   double exclamation mark
!?   U+203D   interrobang
??   U+2047   double question mark
?!   U+2048   question exclamation mark
!?   U+2049   exclamation question mark
```

**Excluded (60):** the inverted marks (`!` U+00A1, `?` U+00BF) open a
sentence; the leaders (`..` U+2024, `...` U+2026, `-` U+2025) extend one; the
comma, colon and semicolon - with the dashes and the middle dot, the
`SENTENCE_MIDS` group - continue one; the signs (`#` `%` `&` `*` `/` `@`
`\` `§` `¶`) appear anywhere; the primes (`'` `''` `'''`) appear
mid-sentence.

**End condition.** A marker only closes a sentence when a space follows it.

---

## `SENTENCE_MIDS`

The marks a sentence **continues** with: they stand inside a sentence and
never open or close one. A watermark frame never uses them - a name in
apposition may sit between them, a frame may not.

**Source.** The same prose-block enumeration that built `PAIRS`,
`SENTENCE_ENDS` and `QUOTES`: every mark of the four blocks that neither
ends a sentence nor stands as a quote or a pair, but continues one.

**Result: 11 marks.**

```
,    U+002C   comma
:    U+003A   colon
;    U+003B   semicolon
-    U+002D   hyphen-minus
‐    U+2010   hyphen
‑    U+2011   non-breaking hyphen
‒    U+2012   figure dash
–    U+2013   en dash
—    U+2014   em dash
―    U+2015   horizontal bar
·    U+00B7   middle dot
```

**Excluded:** the eight `SENTENCE_ENDS` close a sentence, the inverted
marks (`!` U+00A1, `?` U+00BF) open one, the leaders (`..` U+2024, `...`
U+2026, `-` U+2025) extend one, the quotes and pairs are structure, and
the signs (`#` `%` `&` `*` `/` `@` `\` `§` `¶`) and primes appear anywhere
in prose.

**Apposition test.** A name in apposition sits between three of them
(`— Kiều —`, `- Kiều -`, `· Kiều ·`); a watermark frame never does.

---

## `QUOTES`

The quotation pairs of the prose blocks, kept whole for dialogue: a quote
is read as a pair, never alone. The site boundary itself does not
pair-match: it takes the single non-blank character before the word, and
when `is_closer_quote` counts it among the seven closing marks the
removal starts at the word instead of the sentence start.

**Source.** The same prose blocks: the ASCII pair, the typographic singles
and doubles, and the quotation pairs PAIRS also keeps. The seven closers
come from both groups: `"` `'` and `'` U+2019 from the pairs PAIRS
leaves out, `"` U+201D `>>` U+00BB `>` U+203A `]` U+2046 from the pairs
it keeps.

**Result: 10 pairs.**

```
" "        U+0022 / U+0022   quotation mark (self-closing)
' '        U+0027 / U+0027   apostrophe (self-closing)
‘ ’        U+2018 / U+2019   left/right single quotation mark
‚ ’        U+201A / U+2019   single low-9 / right single quotation
“ ”        U+201C / U+201D   left/right double quotation mark
„ ”        U+201E / U+201D   double low-9 / right double quotation
‟ ”        U+201F / U+201D   double high-reversed-9 / right double
« »        U+00AB / U+00BB   left/right-pointing double angle quotation
‹ ›        U+2039 / U+203A   single left/right-pointing angle quotation
⁅ ⁆        U+2045 / U+2046   left/right square bracket with quill
```

---

## The four rules, in order

**Application order:** URL > spelled credit > foreign word > frame - rules 1-3
keep priority and their sentence/marks bases; rule 4 only reads what they
left.

```
strip(block) = release_images(strip_lines(hold_images(block)))
strip_lines(line) = strip_framed(strip_foreign(strip_spelled(strip_site(line))))
```

**Images.** `hold_images()` lifts every `![](...)` span out of the text before the
chain runs and `release_images()` puts them back, in order, after it. An image
the site serves is content and no rule reads it as a credit: a frame or a site
credit glued to a picture still goes while the picture stays, and a block that
held only pictures comes back as those pictures instead of empty. A removal
never crosses a picture either - `strip_with()` drains the parts of its span
that are not a held image - and a changed line left holding only a placeholder
stays, because a held image is content where a bare marker is husk. A
placeholder is not a mark either: `is_frame_mark()` and `is_exotic_mark()`
skip it, so rule 4 cannot frame two pictures or close a credit with one.

Every line is cleaned through its body only: nested quote markers and list
bullets are structure - detached before the rules run and reattached after
(`- item` and `> > text` keep their markers; a line whose body is only a
credit goes entirely). A changed line whose trimmed body holds no
alphanumeric character is the prefix's husk - the frame took the content
and only a marker survives - so the line goes entirely instead of
re-emitting the bare marker (`> * Read frewebnovel.com now. Nоvеl *`
leaves nothing, not a lone `>`). A held image is the one thing that
counts against it: a line whose remaining body is only a placeholder
stays, so the picture survives a credit that shared its line.

**Line prefix.** The chain runs on the body after the line prefix
(`>`, list bullet) is detached. When it finds nothing, the raw line is
read once: a frame whose left mark *is* the prefix (`* Nоvеlight * The
gate opened.`) is read there, and the prefix leaves with the span that
consumed it - a bullet standing outside the frame stays (`* Some prose
* Nоvеlight * more` keeps its bullet). When another pass already edited
the body, the joined line is checked for a frame once instead: the
chain leaves the body frame-free, so any frame found there uses the
prefix (`* Nоvеlight * The gate opened. Read frewebnovel.com now.` ->
`The gate opened.`), and the check stops at the frame - unrelated list
or quote markers are not reinterpreted.

The four rules share five tools; the detail of every step (where it starts,
what it looks for, when it stops) is in each rule below.

| Tool | Role |
|:--|:--|
| `plain_view()` | the line without escapes or single-letter pairs; each remaining char keeps its source index |
| `removal_span(base, start, end)` | the rule's base span widened on both sides to the pair `pair_of()` finds |
| `source_span()` | the plain-view indices read back in the source text; the `\` goes with the mark it escapes |
| `squash()` | closes the space the removal opened (one space, or nothing if the gap touches an edge) |
| `hold_images()` / `release_images()` | `![](...)` spans leave the view before the rules and come back after, in order |

### Point 0: scope

**Premise.** The pass fires only on a credit's marks: a domain (`x.y`,
rule 1), a spelled run (rule 2), or letters outside the prose blocks -
inside the word (rule 3's three readings); rules 1-3 read inside the
word and never the marks around it. Rule 4 reads exactly that: the frame
itself - two marks (possibly different, never a quote or a pair) around
a word that holds a foreign letter, or the same exotic mark on both
sides without a word (Rule 4 below). A line that
carries none of these is out of scope and stays: an ASCII notice
(`stolen from novelbuddy`), a character name (`Punchnoi`), a plain
phrase. That is the filter working, not a miss. No site or domain name
is matched anywhere in the code.

### Rule 1: site name (URL)

**Premise.** A dot: `x.y`. The domain is the whole token before the dot,
back to the space or another dot, made of alphanumeric characters, `-`,
`\` and `/`.

**Threshold.** `MIN_DOMAIN` (6) token characters including `MIN_SIDE` (3)
letters; `MIN_SIDE` (3) characters for `y`, at most `MAX_EXT` (8); the first
character after the dot must be lowercase. The length drops `Rain.exe`; the
character check drops ellipsis prose (`I...don't...hmm`); the `y` ceiling
drops a prose period glued to a long styled credit
(`before\.𝕔𝕣𝕖𝕕𝕚𝕥` is not a host, so the sentence stays), and a markdown
link destination is structure, not a credit: the scan walks left from the
candidate to the nearest `)` or `(` and skips it when that `(` is the
destination's (`](` before it) - the region, not the candidate span, so
every candidate inside one destination reads the same way
(`www.example.com` after a failed `www.`, a path dot after
`example.com`).

**Steps.**
1. **View.** `first_site` reads its own view of the line: markdown escapes dropped and
   every `(`/`)` pair taken out, so a name the site broke up still reads whole
   (`free(w)ebnovel(.)com` reads `freewebnovel.com`). The span it returns starts
   at the first character of the token in the source, so the quote check later
   still sees the dialogue before the site.
2. **Find the site.** *Starts*: every `.` in the line, left to right.
   *Looks for*: before the dot, `x` = the whole token back to the space or
   previous dot, >= `MIN_DOMAIN` (6) characters with >= `MIN_SIDE` (3) letters,
   all alphanumeric/`-`/`\`/`/` (the hyphen counts: `novel-fire` is 10); a leading `://` scheme is skipped for the token read
   (`https://freweovel.com` reads `freweovel.com`), while the span still starts at the token start; after the
   dot, the first letter must be lowercase, then `y` = at least `MIN_SIDE` (3)
   and at most `MAX_EXT` (8) alphanumeric characters - except a two-character
   `y` directly before a path
   (`freweovel.co/chapter-1` is a credit, `focusboost.sh:` is a file). A
   markdown link destination is skipped whole: from the candidate the walk
   goes left balancing parentheses - a `)` opens a depth, a `(` closes one,
   and only a `(` that is still unmatched and preceded by `]` marks the URL
   as structure (`[guild notice](https://example.com)` keeps its
   sentence), so a credit that exists only as a destination is not taken
   by this rule. A plain unmatched `(` does not end the walk, which is what
   lets a candidate that starts inside a parenthesised path segment be read
   the same way as any other (`[notice](https://example.com/(folder.name/subdomain.example.com))`
   keeps its sentence), and a later candidate in the same destination
   (`https://www.example.com` after a failed `www.`,
   `https://example.com/chapter.html` after a path dot) is caught by the
   same region walk even though its span no longer contains `](`. A quote or angle mark wrapping the name is a token boundary too, not part of the host: `Visit "frewebnovel.com"` and `See <<frewebnovel.com>>` both read the label as `frewebnovel`. In the source, a raw `(` right after the dot rejects that candidate - the pair owns those letters - and the next dot is tried, so a later host still reads (`prefix.(hello) ... frewebnovel.com` finds the site); an escaped paren passes (the obfuscation family, `novel\.\(c\)om`). *Stops*: at a space, a dot, or a wrapping quote/angle for `x`; if `x` or `y`
   is too short, `y` runs past `MAX_EXT`, or the token holds a forbidden
   character, the next dot is
   tried. *Success*: the span starts at the first char of the token and ends
   just after the last character of the site.
3. **Base: the sentence.** *Starts*: the beginning of the site. *Looks for*:
   leftwards, the previous sentence end (`SENTENCE_ENDS` followed by a
   space), stepping past that sentence's closing punctuation and the gap after it;
   rightwards, the next one. *Stops*: at a mark, or at the start/end
   of the line. *Result*: the whole sentence, from the previous sentence end
   (or line start) to the next (or line end), the found sentence end taking
   the closing punctuation after it (`." ` closes exactly like `. `).
   *Exception*: a closing quote (`QUOTES`) standing directly before the site is the
   boundary when the quoted speech has no sentence end of its own - the base
   starts at the site (`He said "Hi there" freweovel.com now.` keeps the
   quote). A dual quote (`"` or `'`) counts as closing only with an odd
   count of its own kind before it, so the opening quote of
   `Visit 'frewebnovel.com'` opens on the site and the sentence goes with
   it. The same boundary fires when the speech closed to the left is
   already finished: the scan stops right after that closing quote, so the
   dialogue stays and only the credit leaves (`He said "Hi there" Read
   freweovel.com now.` -> `He said "Hi there"`).
   *Exception - glued styled credit*: when the source dot is escaped
   (`\.`), the extension carries letters outside the prose blocks, the
   domain is plain prose with no further obfuscation mark, nothing but
   whitespace follows the candidate, and the domain does not open its own
   sentence (line start, or a sentence end before it), the dot is a prose
   period glued to a credit, not a host: the span is the extension alone,
   so only the credit leaves (`The gate opened\.𝓷𝓸𝓿𝓮𝓵` -> `The gate opened\.`).
   A raw dot is a host separator and the address keeps its whole sentence
   (`Read freewebnovel.𝓬𝓸𝓶` -> `""`), and an obfuscated domain
   (`fr\(e\)ewebn\(o\)vel\.𝓬𝓸𝓶`) fails the mark check and goes whole -
   the classes split on the source text, not on the extension's shape.
4. **Widen: the pair.** *Starts*: both ends of the span. *Looks for*: left, a
   `PAIRS` opener; right, its matched closer, reachable by stepping through
   non-alphanumeric characters; the walk also stops at a sentence-end mark.
   *Stops*: at a letter, a sentence end, or the end of the line; the widest
   pair wins and must hold at least one letter. *Result*:
   `removal_span()` = union of the base span and the pair.
5. **Back to source.** `source_span()`: plain-view indices read in the source
   text; a hidden pair wrapping the first removed char leaves with it, except
   when a sentence end sits just before the opener - then the pair past the
   boundary belongs to the next sentence and stays whole
   (`X f-r-e-e.(h)ello` keeps `(h)`, `f-r-e-e--(h)ello` still takes the pair);
   a `\`
   before a removed mark leaves with it; the `\` run before the first
   *retained* char stays whole (`\\*italic*` keeps both backslashes). *Stops*: if the span is empty (`to <= from`), nothing is
   removed.
6. **Remove.** `drain` the span, then `squash()` closes the opened space.
7. **Pair beside.** *Starts*: the resume position. *Looks for*: the next
   non-whitespace char is a `PAIRS` opener whose pair holds a letter -> its
   pair leaves too; a letterless pair is text and stays.
   *Exception*: if the removal consumed a sentence end that closes (a
   space follows it), the pair belongs to the next sentence and stays; and
   if the span already widened into a pair at step 4, that pair went with
   the removal, so the follow-up pair belongs to the next token
   (`(again)` after `(Official version)` stays). Both exceptions live in
   the shared `strip_with`, so rules 1-4 read them the same way.
8. **Loop.** Back to step 1 with the line already reduced; every occurrence
   found is removed.

**Examples.**
```
freewёbnoνel\.com
  -> ""

“Why not give it a shot\? I’ll keep an eye on her\.” freewebnσvel\.cøm
  -> "“Why not give it a shot\? I’ll keep an eye on her\.”"

Visit "frewebnovel.com" for more.
  -> ""

See <<frewebnovel.com>> for more.
  -> ""

Rain\.exe
  -> (kept)               (MIN_DOMAIN: `Rain` is 4)

Is this what mana looks like inside the soul\? I...don't...\.hmm\.
  -> (kept)               (the `...` (U+2026) token fails the whitelist)

The rumbling sounded different from before\.𝕔𝕣𝕖𝕕𝕚𝕥𝕔𝕣𝕖𝕕𝕚𝕥
  -> "The rumbling sounded different from before\."   (y > MAX_EXT)

She checked the [guild notice](https://example.com) before leaving.
  -> (kept)               (link destination is structure)

She checked the [guild notice](https://www.example.com) before leaving.
  -> (kept)               (region walk: a later candidate in the same destination)

The gate opened\.𝓷𝓸𝓿𝓮𝓵
  -> The gate opened\.    (glued styled credit: only the extension leaves)

Read freewebnovel.𝓬𝓸𝓶
  -> (removed)             (raw dot: the address takes its sentence)

Read latest chapters at freёweɓnovel\.com Only\.
  -> (removed)             (corpus: a credit line goes whole)

```

**Residual (0 corpus occurrences):** a glued styled credit with prose
after it (`The gate opened\.𝓷𝓸𝓿𝓮𝓵 was heard`) still reads as a host and
takes its sentence - the glue only fires when the candidate runs to the
end of the line; a credit that exists only inside a link destination is
left to rules 2-3 (the visible-text form is still taken here).

**Residual (0 corpus occurrences):** a credit behind an *unclosed* link
destination (`[title](see (https://freweovel.com)`) is kept - with an
unmatched `](` the walk cannot tell where the destination ends, and the
rule keeps rather than deletes in an ambiguous line. The closed form of
the same string is a real destination and keeps for the structural reason;
both are pinned by `a_destination_with_unbalanced_parens_keeps_its_credit`.

**Residual (0 corpus occurrences):** a host whose extension runs past
eight letters (`novelbuddy.insurance`, nine) is not read as a host, so its
credit line survives; `novelbuddy.online` (six) and `novelbuddy.services`
(eight) are still taken. Multi-label country domains (`freewebnovel.co.uk`)
were already invisible to this rule and stay that way - `co` fails
`MIN_DOMAIN`. Pinned by `a_nine_letter_extension_is_not_a_host` and
`an_eight_letter_extension_is_a_host`.

### Rule 2: spelled credit

**Premise.** A word where letters and signs alternate. Each letter stands
alone, separated from the next by at least one sign.

**Threshold.** At least `MIN_LETTERS` (3) letters and `MIN_SEPARATORS` (3)
separators.

**Steps.**
1. **View.** `plain_view()`: the line without escapes or single-letter pairs.
2. **Find the spelled word.** *Starts*: every letter whose previous char is
   not alphanumeric (a letter after an apostrophe followed by a letter, as in
   `don't`, is ignored). *Looks for*: a letter standing alone (followed by a
   non-alphanumeric char), then a gap of signs, then another lone letter, and
   so on, with every gap uniformly blank or uniformly signs - a gap mixing a
   sign with a space ends the run - and one gap kind through the whole run
   (all blank or all signs); a letter
   glued to the next; a gap holding a pair mark (the pair belongs to the
   text); the next gap letter not standing alone either (the gap leads into
   a glued word: `a-b-c-dog` -> we stop before counting that gap); a gap
   holding two literal dots (glitch typography like `L...o...s...`); a change
   of gap width. *Threshold*: `MIN_LETTERS` (3) letters **and**
   `MIN_SEPARATORS` (3) separators, otherwise the scan resumes at the next
   letter; a run that reaches `MAX_SPELL_SPAN` is not a credit and the scan
   resumes at the end of that run, never at a suffix of it. *Final guard*: a run whose letters are all identical (`I- I- I`,
   a stutter) or all vowels (`a, e, i, o, u`, an enumeration) is not a
   credit.
3. **Base: the worn marks.** *Starts*: both ends of the run. *Looks for*:
   each side, the non-whitespace marks nearest the letters (spaces are
   stepped over, never counted); a letterless pair stops the walk there - the
   pair and anything past it are text. *Stops*: at the first alphanumeric
   character on each side; on the left a sentence end stops the walk
   before it (it stays with the previous sentence), on the right the
   sentence end and its contiguous punctuation leave with the run and
   the walk stops there (the next sentence and its pair stay). *Rule*: one mark per turn per side, nearest
   first; if a side has no marks, everything left on the other side leaves
   with the run.
4. **Widen: the pair.** *Starts*: both ends of the run. *Looks for*: left, a
   `PAIRS` opener; right, its matched closer, reachable by stepping through
   non-alphanumeric characters; the walk also stops at a sentence-end mark.
   *Stops*: at a letter, a sentence end, or the end of the line; the widest
   pair wins and must hold at least one letter. *Result*:
   `removal_span()` = union of the worn marks and the pair.
5. **Back to source.** `source_span()`: plain-view indices read in the source
   text; a hidden pair wrapping the first removed char leaves with it, except
   when a sentence end sits just before the opener - then the pair past the
   boundary belongs to the next sentence and stays whole
   (`X f-r-e-e.(h)ello` keeps `(h)`, `f-r-e-e--(h)ello` still takes the pair);
   a `\`
   before a removed mark leaves with it; the `\` run before the first
   *retained* char stays whole (`\\*italic*` keeps both backslashes). *Stops*: if the span is empty (`to <= from`), nothing is
   removed.
6. **Remove.** `drain` the span, then `squash()` closes the opened space.
7. **Pair beside.** *Starts*: the resume position. *Looks for*: the next
   non-whitespace char is a `PAIRS` opener whose pair holds a letter -> its
   pair leaves too; a letterless pair is text and stays.
   *Exception*: if the removal consumed a sentence end that closes (a
   space follows it), the pair belongs to the next sentence and stays; and
   if the span already widened into a pair at step 4, that pair went with
   the removal, so the follow-up pair belongs to the next token
   (`(again)` after `(Official version)` stays). Both exceptions live in
   the shared `strip_with`, so rules 1-4 read them the same way.
8. **Loop.** Back to step 1 with the line already reduced; every spelled word
   found is removed.

**Examples.**
```
 Even \{N•o•v•e•l•i•g•h•t\} Punchnoi failed to keep up with her and had to give up\.
  -> " Even Punchnoi failed to keep up with her and had to give up\."

I\- I\- I
  -> (kept)               (stutter: every letter is the same)

L\.\.\.o\.\.\.s
  -> (kept)               (a two-dot hole: typography, not a credit)

```

### Rule 3: foreign word

**Premise.** A word whose letters sit outside the prose blocks (`is_prose`:
prose blocks plus any whitespace) reads as a credit **by shape**: no site
name is listed anywhere in the code.

**Threshold.** Three readings, all name-free:
1. *Ratio* - at least half of the word's alphabetic letters, **less one**,
   sit outside the prose blocks (`foreign * 2 >= letters - 1`), **and**
   the word's own sentence holds at most two
   English words besides it, **and** the word is not pure CJK. The two
   guards keep prose safe: the CJK gloss and the Korean onomatopoeia
   inside an English sentence never fire. The one-letter slack is what
   lets a run whose letters sit mostly in a prose block still read:
   `ƝƟВƐ` counts `Ɛ` (U+0190) as prose, so the plain half asks for
   `4 >= 5` and misses.
2. *Spike* - at least 5 ASCII letters carrying 1 or more letters outside
   the prose blocks, at most a quarter of the letters (the styled letters
   planted inside an ASCII word), **and** no sentence end anywhere in the
   word's own sentence. This is what catches the domain-less Delve
   credits; the sentence-end condition is what keeps a styled letter in
   prose.
3. `MIN_FOREIGN` (3) foreign letters on their own.
4. *Accented* - a word with no ASCII letter, at least six letters and at
   least two letters outside the prose blocks, not pure CJK. This reads
   obfuscated site names whose accented letters sit in the prose blocks
   (`ŔÃNȎBËś` -> `ranobes`).

The spike is the only reading a 1-2 foreign letter word can match, and
it needs no sentence end: `The chapt𝒆r ended before dawn.` keeps the
word, a period-less credit fragment does not.

**Steps.**
1. **View.** `plain_view()`: the line without escapes or single-letter pairs.
2. **Find the foreign word.** *Starts*: every alphanumeric char whose
   previous char is not alphanumeric (word start). *Looks for*: the word =
   the full alphanumeric run; counts its alphabetic letters that sit
   **outside the prose blocks** (`is_prose`: prose blocks plus any
   whitespace). *Threshold*: the three shape readings of *Threshold*
   above - ratio with its two guards, spike, `MIN_FOREIGN` (3). *Stops*: at the end of the alphanumeric run;
   otherwise the next word is tried.
3. **Base.** *Starts*: the found word. *Looks for*: two cases - when the word has fewer than `MIN_FOREIGN` foreign letters (the weak-spike case: its own sentence goes only because the spike already proved no sentence end sits in it) or little English is left in the word's sentence (at most 3 English words outside it), the whole sentence goes (rule 1's construction: previous sentence end to next, quote guard, closed-speech barrier); with `MIN_FOREIGN` or more foreign letters **and** more English around it the word gives up its worn marks, same as rule 2 (`spelled_span()`: nearest non-whitespace marks, one per turn per side, stop at the first alphanumeric; empty side -> everything left on the other side leaves). *Stops*: the sentence end or the first alphanumeric (marks case).
4. **Widen: the pair.** *Starts*: both ends of the word. *Looks for*: left,
   a `PAIRS` opener; right, its matched closer, reachable by stepping
   through non-alphanumeric characters; the walk also stops at a
   sentence-end mark. *Stops*: at a letter, a sentence end, or the end of
   the line; the widest pair wins and must hold at least one letter.
   *Result*: `removal_span()` = union of the worn marks and the pair.
5. **Back to source.** `source_span()`: plain-view indices read in the source
   text; a hidden pair wrapping the first removed char leaves with it, except
   when a sentence end sits just before the opener - then the pair past the
   boundary belongs to the next sentence and stays whole
   (`X f-r-e-e.(h)ello` keeps `(h)`, `f-r-e-e--(h)ello` still takes the pair);
   a `\`
   before a removed mark leaves with it; the `\` run before the first
   *retained* char stays whole (`\\*italic*` keeps both backslashes). *Stops*: if the span is empty (`to <= from`), nothing is
   removed.
6. **Remove.** `drain` the span, then `squash()` closes the opened space.
7. **Pair beside.** *Starts*: the resume position. *Looks for*: the next
   non-whitespace char is a `PAIRS` opener whose pair holds a letter -> its
   pair leaves too; a letterless pair is text and stays.
   *Exception*: if the removal consumed a sentence end that closes (a
   space follows it), the pair belongs to the next sentence and stays; and
   if the span already widened into a pair at step 4, that pair went with
   the removal, so the follow-up pair belongs to the next token
   (`(again)` after `(Official version)` stays). Both exceptions live in
   the shared `strip_with`, so rules 1-4 read them the same way.
8. **Loop.** Back to step 1 with the line already reduced; every foreign word
   found is removed.

**Examples.**
```
Yeah\, ✪ Nоvеlіgһt ✪ \(Official version\) there was no other way to describe it\.
  -> "Yeah there was no other way to describe it\."

The sourc𝗲 of this content is fre\(e\)webnovel
  -> ""

The source of this c𝓸ntent is fr\(e\)𝒆webnovel
  -> ""

Read latest chapters at f\(r\)eewebnov𝒆l Only
  -> ""

요승\(妖僧\)
  -> (kept)               (gloss: each word holds only 2 foreign letters)

```

### Rule 4: standardized frame

**Premise.** A frame, two shapes:
- **with a word**: two non-alphanumeric marks bracket a word - the
  marks **may differ** (`# Nоvеlight #`, `* Nоvеlight *`), but never a
  quote or a pair (quotes and pairs belong to `QUOTES`/`PAIRS`) and
  never a mark the sentence owns: `SENTENCE_ENDS` or `SENTENCE_MIDS`
  (`, : ;`) - a frame closed by sentence punctuation is prose
  structure, a name in apposition (`He asked, Kiều, before leaving.`
  keeps the name), never a watermark. The word must hold **at least
  one letter outside the prose blocks**;
- **without a word**: the **same** exotic mark (outside the prose
  blocks) on both sides with only whitespace between them
  (`❁ ❁ (Don't copy, read here)` - the nameless credit of 190.1).

The first shape keeps ASCII marks (`#`) because the word's foreign
letter is the evidence; the second demands exoticness **and** identity
of the two marks, otherwise ASCII punctuation around prose
(`Your Contribution: <>`) and a scene separator of two different music
notes (`♩ ♫`) would be eaten - both are regression tests.

**Threshold.** No numeric constant: shape only - at least one letter
outside the prose blocks in the framed word **and** an ASCII skeleton
(ASCII letters >= foreign letters, the shape of the site's names) **and**
frame marks that are not sentence marks (`SENTENCE_ENDS`/`SENTENCE_MIDS`),
or the same exotic mark on both sides without a word.

**Steps.**
1. **View.** `plain_view()`: the line without escapes or single-letter pairs.
2. **Find the frame.** *Start*: every non-alphanumeric non-whitespace
   char that is neither a quote nor a pair mark. *Search* - with-word
   shape: a run of the mark, spaces, one alphanumeric word, spaces, a
   mark (which may differ from the first); the word must hold at least
   one letter outside the prose blocks **and** more ASCII letters than
   foreign ones (the Latin skeleton), otherwise restart after the
   opening mark's run. Without-word shape: at least one space, then the
   **same** exotic mark as the first. *Threshold*: a foreign letter in
   the word; an identical exotic mark for the without-word shape.
   *Stop*: word without a foreign letter, no closing mark, a closing
   mark that is not exotic, a mark on either side that is a sentence
   mark (`SENTENCE_ENDS`/`SENTENCE_MIDS`), or not identical
   (without-word shape) - restart after the run.
3. **Base: the frame itself.** The found span *is* the base span
   (identity): no sentence, no worn marks.
4. **Widen: the pair.** `removal_span()` - same as rules 1-3: it is
   `pair_of()` that takes the lettered parenthetical glued **after** the
   frame (`❁ ❁ (Don't copy, read here)` leaves as one block, a
   letterless parenthetical stays); no dedicated parenthetical reading.
5. **Back to source.** `source_span()` - same as rules 1-3.
6. **Removal.** `drain` of the span, then `squash()`.
7. **Pair beside.** same as rules 1-3.
8. **Loop.** same as rules 1-3.

**Examples.**
```
Yes, ... the # Nоvеlight # opportune time for an invasion?
  -> Yes, ... the opportune time for an invasion?

Is it the # Nоvеlight * end?
  -> Is it the end?               (different marks allowed)

knelt down, ❁ ❁ (Don't copy, read here) falling face-first ...
  -> knelt down, falling face-first ...

*italic* and **bold** stay
  -> (kept)               (word holds no letter outside the prose blocks)

"♩ ♫ \~" stays
  -> (kept)               (scene separator: two different notes)

*Рeй* in a busy sentence stays
  -> (kept)               (foreign-dominant: ASCII skeleton required)

He asked, Kiều, before leaving.
  -> (kept)               (sentence marks never frame)

* Nоvеlight * The gate opened.
  -> The gate opened.     (the prefix is the frame's left mark)
```

**Closed by the ASCII skeleton:** foreign-dominant emphasis
(`*Рeй*`) and a short fully foreign word in an ASCII frame
(`# ЖЖ #`) inside a busy sentence - rule 3 misses those (its
English-words guard, and `MIN_FOREIGN` = 3), so rule 4 was eating them
without the guard; ASCII >= foreign keeps them. Proven A/B, regression
test `a_foreign_dominant_frame_stays`.

**Residual inherited from rule 3 (0 corpus occurrences):** a fully
foreign word of >= 3 letters (`кофе`) is always taken by rule 3 before
rule 4 sees it - `strip("кофе")` returns `""` with no frame at all.
Standardizing it would mean touching `MIN_FOREIGN`, rule 3's other
threshold - the ratio itself already moved once, to
`foreign * 2 >= letters - 1` (one corpus A/B at 0 diff over the 240
chapters, suite still green, both known misses of a run with a prose
letter inside it closed). Pre-existing behaviour, not introduced by
rule 4 - left as is.

**Residual (0 corpus occurrences):** a name with Latin-extension letters
framed by a non-sentence mark (`* Kiều *`) is still taken - the ASCII
skeleton passes (3 ASCII letters >= 1 foreign). The dash and middle-dot
frames (`- Kiều -`, `· Kiều ·`) keep the name since round 3: they are
`SENTENCE_MIDS`, and a sentence mark never frames. Corpus check:
the Latin-extension letters occur on 26 lines, all inside watermark
tokens (credits and garbles), never in a prose name.

---

## Standardisation

| Element | Rule 1 (URL) | Rule 2 (spelled) | Rule 3 (foreign) | Rule 4 (frame) |
|:--|:--|:--|:--|:--|
| Threshold | `MIN_SIDE` + `MIN_DOMAIN` + `MAX_EXT` | `MIN_LETTERS` + `MIN_SEPARATORS` | shape: ratio / spike / `MIN_FOREIGN` | shape: foreign letter + ASCII skeleton in the word, frame marks outside `SENTENCE_ENDS`/`SENTENCE_MIDS` / identical exotic mark without a word (no numeric constant) |
| Base span | whole sentence, or the extension alone for a glued styled credit | marks + letters | sentence (weak spike, or little English around) / marks + letters | the frame itself (identity span) |
| Pair widening | `removal_span()` | `removal_span()` | `removal_span()` | `removal_span()` |
| Pair reading | `pair_of()` | `pair_of()` | `pair_of()` | `pair_of()` |
| Unescaped view | `plain_view()` | `plain_view()` | `plain_view()` | `plain_view()` |
| Index mapping | `source_span()` | `source_span()` | `source_span()` | `source_span()` |
| Space join | `squash()` | `squash()` | `squash()` | `squash()` |
| Pair after removal | yes, if it holds a letter, not past a sentence end, not when the span widened into a pair | yes, if it holds a letter, not past a sentence end, not when the span widened into a pair | yes, if it holds a letter, not past a sentence end, not when the span widened into a pair | yes, if it holds a letter, not past a sentence end, not when the span widened into a pair |
| Image spans | `hold_images()` / `release_images()` | same | same | same |

The four rules share the same reading and removal primitives. The only
difference is the premise (what to find) and the base span (what to remove
first). The pair is no longer a branch that replaces the span: it widens it,
in all four rules. The image guard sits outside the chain, so it holds for all
four the same way `plain_view()` does.

## Status

Implemented in PR #65, merged into `pr/chikari-watermark-v5` as
`6f2b1938`, both sources: 66 en.chikari tests (9 new; the same suite runs
71/71 in the dev bank), 240-chapter corpus unchanged (0 false positives,
0 misses), 9 real chikari/NovelBuddy lines removed surgically;
fmt/clippy wasm32 `-D warnings`/package/verify green on en.chikari
**and** en.novelbuddy, whose `watermark.rs` ships byte-identical
(sha256 `87e7d1b14a4c`, rule 3's ratio with its one-letter slack).
`en.novelarchive` takes the same file on this fork; upstream's own copy
is what the upstream PR carries, so the two differ there by design.
Sourcery review (4 comments) addressed in `8b172c1b` and `cbba12fe`.
CodeRabbit round 1 (3 comments) answered in `70b30e5b`/`0d1cc040`: the
extended-Latin foreign-count carve-out was replaced by the sentence-mark
premise above, the enclosing-paren widening was rejected as shared
rules 1-3 behaviour (finding withdrawn), and the line-prefix miss was
closed by the raw-line retry. CodeRabbit round 2 (4 comments) answered
in `8e65bab4`: `MAX_EXT` bounds the host extension so a glued credit's
sentence stays, the pair-beside step is skipped when the span already
widened into a pair, a markdown link destination is no longer read as a
site, and the detached prefix is re-checked for a frame after another
pass edits the body. CodeRabbit round 3 (3 comments) answered in
`ae406bc0`: the link-destination exclusion walks the region left of the
candidate so every candidate inside one destination stays prose, a glued
styled credit beside a plain unobfuscated domain mid-sentence loses only
its extension, a changed line with no alphanumeric left is dropped with
its prefix, and `SENTENCE_MIDS` gains the dashes and the middle dot so a
framed name between them keeps its sentence. Two follow-ups on that round
were answered in `2921605e`: the
link-region walk balances parentheses so a parenthesised path segment
inside one destination no longer leaks a candidate, and the glued credit
requires an escaped source dot so a raw-dot address
(`Read freewebnovel.𝓬𝓸𝓶`) keeps its whole sentence. Three commits then tidy rule 1 without changing a value: `f4f5d5fe`
groups the numeric constants by the rule that reads them (rule 1, rule 2,
rule 3 - a pure move) and pins the extension ceiling at eight with its
two boundary tests (a nine-letter extension is not a host, an
eight-letter one is), `a1cae95b` lets the region walk pass a plain
unmatched `(` so a candidate starting inside a parenthesised destination
is read instead of swallowing its sentence - and pins the keep decision
for a destination whose parens do not balance - and `595c40f2` cuts the
per-line work with no behaviour change (pre-sized collectors,
`narrow_pairs` folded into `plain_view`, an all-prose early-out for the
foreign and framed stages, a retry that re-runs only the frame rule, and
the paren branches `dot_site` cannot reach: the 240-chapter corpus runs
3.71 s -> 1.04 s with byte-identical output), `a35288ed` swaps two
counting loops for their standard primitives (the letter floor stops at
`MIN_SIDE` instead of walking the whole domain, and `sentence_span` carries
the quote parity instead of recounting the prefix for every candidate), and
`fb7333cf` bumps en.chikari to source version 6 and en.novelbuddy to 11 -
the versions Aidoku readers saw at that point.
Upstream PR #960 is not
touched (stays on `9ebf002d`). `2e8d508d` gives rule 3's ratio its one-letter
slack (240-chapter corpus unchanged, both known misses closed); `43adae6f`
puts the same detector on en.novelarchive, so the fork ships one
`watermark.rs` (`99f3fdfce9acfd8d`) across three sources; `en.chikari` and
`en.novelbuddy` share one `markdown.rs` (`21bc46c278c3c36a`), while
`en.novelarchive` carries upstream's converter (`4f00f94e2122d78d`);
`0ff0e921` holds `![](...)` spans
out of the detector, so an image the site serves is never read as a credit and
an image-only block comes back as its pictures, carried by fork PR #67.
`812897b5` keeps the picture when a credit shared its line - the removal
stops at a held image and a changed line left holding only a placeholder stays
(742-file corpus unchanged; Sourcery's high finding, reproduced first),
`d1738441` reads `hide_mtl()` once per Discover load instead of once per feed,
`2f73dd45` sends en.novelarchive the headers novelarchive.st requires (browser
user agent plus `Accept-Language`, 403 -> 200 measured on the same URL) and
`4fff7778` renames the source NovelArchive and takes it to version 3.
CodeRabbit's round on the PR is answered in `8b9bf2d1` - a held placeholder is
excluded from `is_frame_mark()` and `is_exotic_mark()`, so rule 4 no longer
frames two images and drains the space between them - and `14429d8d` - a home
whose feeds are all failed or emptied by hide-MTL returns the failure instead
of a blank layout.
Later corpus additions: `1924907` adds the first 12 chapters of Love Letter
From The Future from en.chikari and en.novelbuddy (35 files, 777 total), and
the first 12 chapters of The Beginning After The End from both sources add 24
files (801 total). The strip leaves every added file unchanged except the
NovelBuddy prologue, where the stray `eeƖ.c` line is removed as a credit.
