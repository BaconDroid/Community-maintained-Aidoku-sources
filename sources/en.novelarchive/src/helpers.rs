use crate::{
	API_URL, BASE_URL, PAGE_SIZE, USER_AGENT,
	models::{ErrorResponse, Genre, GenreList, Mirror, MirrorChapterList, MirrorList, NovelList},
	settings,
};
use aidoku::{
	Chapter, ContentRating, MangaPageResult, Result,
	alloc::{String, Vec, string::ToString},
	helpers::uri::QueryParameters,
	imports::net::{Request, Response},
	prelude::*,
};
use core::{fmt::Display, mem::take};
use serde::de::DeserializeOwned;

// The genres the site's library excludes when hiding adult novels.
pub const ADULT_GENRES: [&str; 12] = [
	"adult",
	"smut",
	"mature",
	"erotica",
	"ecchi",
	"hentai",
	"explicit",
	"sexual content",
	"nsfw",
	"r-18",
	"lewd",
	"pornographic",
];

// Values the genre list carries that the site treats as categories, not genres.
const NON_GENRES: [&str; 7] = [
	"browse",
	"completed novel",
	"completed novels",
	"latest novels",
	"latest novel",
	"anime & comics",
	"anime and comics",
];

pub fn request<T: AsRef<str>>(url: T) -> Result<Request> {
	Ok(Request::get(url)?
		.header("User-Agent", USER_AGENT)
		.header("Accept", "application/json")
		.header("Accept-Language", "en-US,en;q=0.9")
		.header("Referer", BASE_URL)
		.header("Origin", BASE_URL))
}

pub fn get<T: DeserializeOwned>(url: &str) -> Result<T> {
	parse(request(url)?.send()?)
}

// The genres the filters and settings offer, without the site's category values.
pub fn listed_genres(list: GenreList) -> impl Iterator<Item = Genre> {
	list.genres
		.into_iter()
		.filter(|genre| !NON_GENRES.contains(&genre.value.to_lowercase().as_str()))
}

pub fn parse<T: DeserializeOwned>(response: Response) -> Result<T> {
	let status = response.status_code();
	if !(200..300).contains(&status) {
		match response.get_json_owned::<ErrorResponse>() {
			Ok(body) => bail!("Novel Archive: {}", body.error),
			Err(_) => bail!("Novel Archive returned status {status}"),
		}
	}
	response.get_json_owned()
}

#[derive(Default)]
pub struct SearchParams {
	pub query: Option<String>,
	pub sort: Option<&'static str>,
	pub status: Option<String>,
	pub source: Option<String>,
	pub any_genre: bool,
	pub genres: Vec<String>,
	pub hidden_genres: Vec<String>,
	pub hide_adult: bool,
	pub default_hidden_genres: Vec<String>,
}

impl SearchParams {
	pub fn from_settings() -> Self {
		Self {
			hide_adult: settings::hide_adult(),
			default_hidden_genres: settings::hidden_genres(),
			..Default::default()
		}
	}

	pub fn url(mut self, page: i32) -> String {
		// A genre the search itself includes or excludes wins over the setting.
		let default_hidden: Vec<String> = take(&mut self.default_hidden_genres)
			.into_iter()
			.filter(|genre| !self.genres.contains(genre) && !self.hidden_genres.contains(genre))
			.collect();
		self.hidden_genres.extend(default_hidden);
		if self.hide_adult {
			self.hidden_genres
				.extend(ADULT_GENRES.iter().map(|genre| genre.to_string()));
		}
		let mut qs = QueryParameters::new();
		qs.push("page", Some(&page.to_string()));
		qs.push("per_page", Some(&PAGE_SIZE.to_string()));
		if let Some(query) = &self.query {
			qs.push("search", Some(query));
			qs.push("fuzzy", Some("1"));
		}
		if let Some(sort) = self.sort {
			qs.push("sort", Some(sort));
		}
		if let Some(status) = &self.status {
			qs.push("status", Some(status));
		}
		if let Some(source) = &self.source {
			qs.push("source", Some(source));
		}
		if !self.genres.is_empty() {
			qs.push("genres_include", Some(&self.genres.join(",")));
		}
		if !self.hidden_genres.is_empty() {
			qs.push("genres_exclude", Some(&self.hidden_genres.join(",")));
		}
		if self.any_genre {
			qs.push("genre_match", Some("any"));
		}
		format!("{API_URL}?{qs}")
	}
}

pub fn browse(params: SearchParams, page: i32) -> Result<MangaPageResult> {
	let list: NovelList = get(&params.url(page))?;
	Ok(MangaPageResult {
		has_next_page: list
			.pagination
			.is_some_and(|pagination| pagination.has_next),
		entries: list.novels.into_iter().map(Into::into).collect(),
	})
}

pub fn chapter_url(id: &str, number: impl Display) -> String {
	format!("{BASE_URL}/reader?novel={id}&chapter={number}")
}

pub fn genres(list: &str) -> Vec<String> {
	let mut genres: Vec<String> = Vec::new();
	for genre in list.split(',').map(str::trim) {
		let lowered = genre.to_lowercase();
		if genre.is_empty()
			|| NON_GENRES.contains(&lowered.as_str())
			|| genres.iter().any(|seen| seen.to_lowercase() == lowered)
		{
			continue;
		}
		genres.push(genre.into());
	}
	genres
}

pub fn content_rating(list: &str) -> ContentRating {
	let mut rating = ContentRating::Safe;
	for genre in list.split(',').map(|genre| genre.trim().to_lowercase()) {
		match genre.as_str() {
			"mature" | "ecchi" => rating = ContentRating::Suggestive,
			genre if ADULT_GENRES.contains(&genre) => return ContentRating::NSFW,
			_ => {}
		}
	}
	rating
}

// "Chapter 2315 Nothing Is Certain" gives 2315 and "Nothing Is Certain"; a name without a leading
// number keeps the fallback, and a title that is only a part number ("2") is none.
pub fn number_and_title(name: &str, fallback: f32) -> (f32, Option<String>) {
	let name = name.trim();
	let (number, title) = leading_chapter_number(name).unwrap_or((fallback, name));
	let title = (!title.chars().all(|c| c.is_ascii_digit())).then(|| title.into());
	(number, title)
}

pub fn leading_chapter_number(name: &str) -> Option<(f32, &str)> {
	let (start, rest) = name.split_at_checked("chapter ".len())?;
	if !start.eq_ignore_ascii_case("chapter ") {
		return None;
	}
	let (digits, title) = rest.split_at(
		rest.find(|c: char| !c.is_ascii_digit() && c != '.')
			.unwrap_or(rest.len()),
	);
	let number = digits.trim_end_matches('.').parse().ok()?;
	let separators = [' ', ':', '-', '\u{2013}', '\u{2014}', '.'];
	let title = title.trim_start_matches(separators);
	// Some names repeat the number: "Chapter 2 - 2: The Joy of Being".
	let title = title
		.strip_prefix(digits)
		.filter(|rest| rest.starts_with(separators))
		.map_or(title, |rest| rest.trim_start_matches(separators));
	Some((number, title.trim_end()))
}

pub fn preferred_mirror(
	mirrors: Vec<(Chapter, Option<f32>)>,
	preferred: &str,
) -> Vec<(Chapter, Option<f32>)> {
	let prefix = format!("{preferred}:");
	mirrors
		.into_iter()
		.filter(|(chapter, _)| chapter.key.starts_with(prefix.as_str()))
		.collect()
}

pub fn merge_sources(
	priority: Vec<(Chapter, Option<f32>)>,
	mut other: Vec<(Chapter, Option<f32>)>,
) -> Vec<Chapter> {
	let seen: Vec<f32> = priority.iter().filter_map(|(_, key)| *key).collect();
	other.retain(|(_, key)| key.is_none_or(|number| !seen.contains(&number)));
	let mut chapters: Vec<Chapter> = priority
		.into_iter()
		.chain(other)
		.map(|(chapter, _)| chapter)
		.collect();
	chapters.sort_by(|a, b| {
		let number = |chapter: &Chapter| chapter.chapter_number.unwrap_or_default();
		number(b).total_cmp(&number(a))
	});
	chapters
}

// Mirrors are extra: when their list is slow or fails, the site's own chapters still load.
pub fn mirror_chapters(id: &str, only: Option<&str>) -> Vec<(Chapter, Option<f32>)> {
	let chapters = || -> Result<Vec<(Chapter, Option<f32>)>> {
		// The list can hang for half a minute before a 504.
		let list: MirrorList = parse(
			request(format!("{API_URL}/{id}/sources"))?
				.timeout(8.0)
				.send()?,
		)?;
		let sources: Vec<Mirror> = list
			.sources
			.into_iter()
			.filter(|m| only.is_none_or(|want| m.id == want))
			.collect();
		let mut requests = Vec::new();
		for mirror in &sources {
			requests.push(request(format!(
				"{API_URL}/{id}/sources/{}/chapters",
				mirror.id
			))?);
		}
		Ok(sources
			.iter()
			.zip(Request::send_all(requests))
			.filter_map(|(mirror, response)| {
				Some((mirror, parse::<MirrorChapterList>(response.ok()?).ok()?))
			})
			.flat_map(|(mirror, chapters)| {
				chapters
					.chapters
					.into_iter()
					.map(|chapter| chapter.into_chapter(id, mirror))
			})
			.collect())
	};
	chapters().unwrap_or_default()
}

#[cfg(test)]
mod tests {
	use super::{merge_sources, preferred_mirror};
	use aidoku::{Chapter, alloc::vec};
	use aidoku_test::aidoku_test;

	#[aidoku_test]
	fn only_the_preferred_mirror_survives() {
		let mirrors = vec![
			(
				Chapter {
					key: "fucknovelpia:2".into(),
					chapter_number: Some(2.0),
					..Default::default()
				},
				Some(2.0),
			),
			(
				Chapter {
					key: "novelfire:2".into(),
					chapter_number: Some(2.0),
					..Default::default()
				},
				Some(2.0),
			),
			(
				Chapter {
					key: "fucknovelpia:4".into(),
					chapter_number: Some(4.0),
					..Default::default()
				},
				Some(4.0),
			),
		];
		let kept = preferred_mirror(mirrors, "fucknovelpia");
		assert_eq!(kept.len(), 2);
		assert_eq!(kept[0].0.key, "fucknovelpia:2");
		assert_eq!(kept[1].0.key, "fucknovelpia:4");
	}

	#[aidoku_test]
	fn the_other_side_fills_what_the_priority_lacks() {
		let archive = vec![
			(
				Chapter {
					key: "1".into(),
					chapter_number: Some(1.0),
					..Default::default()
				},
				Some(1.0),
			),
			(
				Chapter {
					key: "2".into(),
					chapter_number: Some(2.0),
					..Default::default()
				},
				Some(2.0),
			),
		];
		let mirror = vec![
			(
				Chapter {
					key: "fucknovelpia:2".into(),
					chapter_number: Some(2.0),
					..Default::default()
				},
				Some(2.0),
			),
			(
				Chapter {
					key: "fucknovelpia:3".into(),
					chapter_number: Some(3.0),
					..Default::default()
				},
				Some(3.0),
			),
			(
				Chapter {
					key: "fucknovelpia:4".into(),
					chapter_number: Some(2.0),
					..Default::default()
				},
				None,
			),
		];
		let merged = merge_sources(archive, mirror);
		assert_eq!(merged.len(), 4);
		assert_eq!(merged[0].key, "fucknovelpia:3");
		assert_eq!(merged[1].key, "2");
		assert_eq!(merged[2].key, "fucknovelpia:4");
		assert_eq!(merged[3].key, "1");
	}
}
