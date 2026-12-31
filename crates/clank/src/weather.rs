use crate::faults::{Faults, Step};
use crate::sent::{Kind, To};
use crate::{Plain, lock, store, web};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TOWNS: &str = "https://geocoding-api.open-meteo.com/v1/search";
const FORECAST: &str = "https://api.open-meteo.com/v1/forecast";
const NOW: &str = "temperature_2m,weather_code";
const DAYS: &str = "temperature_2m_max,temperature_2m_min,precipitation_probability_max,weather_code";
const EVERY: Duration = Duration::from_secs(1200);
const TOO_OLD: Duration = Duration::from_secs(7200);
const IN_FAHRENHEIT: [&str; 5] = ["US", "BS", "BZ", "KY", "PW"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    name: String,
    latitude: f64,
    longitude: f64,
    fahrenheit: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Day {
    low: i64,
    high: i64,
    rain: i64,
    sky: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Sky {
    degrees: i64,
    sky: &'static str,
    today: Day,
    tomorrow: Day,
}

fn sky(code: i64) -> &'static str {
    match code {
        0 | 1 => "clear",
        2 => "some clouds",
        3 => "cloudy",
        45 | 48 => "fog",
        51..=57 => "drizzle",
        61..=67 | 80..=82 => "rain",
        71..=77 | 85 | 86 => "snow",
        95..=99 => "a storm",
        _ => "mixed weather",
    }
}

fn whole(value: &Value) -> Result<i64> {
    Ok(value.as_f64().context("a number is missing in the forecast")?.round() as i64)
}

impl Sky {
    fn read(answer: &Value) -> Result<Self> {
        let day = |at: usize| {
            let find = |name: &str| whole(&answer["daily"][name][at]);
            anyhow::Ok(Day {
                low: find("temperature_2m_min")?,
                high: find("temperature_2m_max")?,
                rain: find("precipitation_probability_max").unwrap_or(0),
                sky: sky(find("weather_code")?),
            })
        };
        let now = &answer["current"];
        Ok(Self {
            degrees: whole(&now["temperature_2m"])?,
            sky: sky(whole(&now["weather_code"])?),
            today: day(0)?,
            tomorrow: day(1)?,
        })
    }
}

impl Sky {
    fn sentence(&self) -> String {
        let sky = match self.sky {
            "clear" => "clear skies",
            "cloudy" => "clouds",
            sky => sky,
        };
        let rain = if self.today.rain >= 50 { " Take an umbrella." } else { "" };
        format!("It's {} degrees with {}, up to {} today.{rain}", self.degrees, sky, self.today.high)
    }
}

pub type Fetch = Box<dyn Fn(&str, &[(&str, String)]) -> Result<Value> + Send + Sync>;

pub struct Weather {
    path: PathBuf,
    fetch: Fetch,
    place: Mutex<Option<Place>>,
    seen: Mutex<Option<(Instant, Sky)>>,
}

fn offline() -> Plain {
    Plain { words: "But I can't reach the weather service.".into(), refusal: false }
}

impl Weather {
    pub fn open(path: PathBuf, fetch: Fetch) -> Result<Self> {
        Ok(Self { place: Mutex::new(store::load(&path)?), path, fetch, seen: Mutex::default() })
    }

    pub fn online(path: PathBuf) -> Result<Self> {
        Self::open(path, Box::new(|url, asked| web::read(Kind::Town.to(To::Weather), url, asked)))
    }

    pub fn move_to(&self, town: &str) -> Result<()> {
        self.settle_in(self.find(town)?)
    }

    pub fn settle_in(&self, place: Place) -> Result<()> {
        store::update(&self.path, &mut *lock(&self.place), |known| *known = Some(place))?;
        *lock(&self.seen) = None;
        self.refresh()
    }

    pub fn find(&self, town: &str) -> Result<Place> {
        let (name, region) = town.split_once(',').unwrap_or((town, ""));
        let (name, region) = (name.trim(), region.trim().to_lowercase());
        let asked = [("name", name.to_owned()), ("count", "10".into())];
        let found = (self.fetch)(TOWNS, &asked).context(offline())?;
        let towns = found["results"].as_array().map(Vec::as_slice).unwrap_or_default();
        let there = |town: &&Value| {
            let parts = ["admin1", "country", "country_code"].map(|part| town[part].as_str().unwrap_or_default());
            parts.iter().any(|part| part.to_lowercase() == region)
        };
        let town = towns.iter().find(there).or(towns.first());
        let town = town.ok_or_else(|| Plain::error(format!("But I can't find a town called {name}.")))?;
        let number = |name: &str| town[name].as_f64().context("a town without a position");
        Ok(Place {
            name: town["name"]
                .as_str()
                .unwrap_or(name)
                .chars()
                .filter(|letter| !letter.is_control())
                .take(60)
                .collect(),
            latitude: number("latitude")?,
            longitude: number("longitude")?,
            fahrenheit: town["country_code"].as_str().is_some_and(|code| IN_FAHRENHEIT.contains(&code)),
        })
    }

    fn ask(&self, place: &Place) -> Result<Sky> {
        let asked = [
            ("latitude", format!("{:.2}", place.latitude)),
            ("longitude", format!("{:.2}", place.longitude)),
            ("current", NOW.into()),
            ("daily", DAYS.into()),
            ("forecast_days", "2".into()),
            ("timezone", "auto".into()),
            ("temperature_unit", if place.fahrenheit { "fahrenheit" } else { "celsius" }.into()),
        ];
        let answer = (self.fetch)(FORECAST, &asked).context(offline())?;
        Sky::read(&answer)
    }

    pub fn elsewhere(&self, town: &str) -> Result<String> {
        let place = self.find(town)?;
        let sentence = self.ask(&place)?.sentence();
        Ok(format!("In {}: {sentence}", place.name))
    }

    pub fn refresh(&self) -> Result<()> {
        let Some(place) = lock(&self.place).clone() else { return Ok(()) };
        let sky = self.ask(&place)?;
        *lock(&self.seen) = Some((Instant::now(), sky));
        Ok(())
    }

    pub fn follow(weather: Arc<Self>, faults: Faults) {
        std::thread::spawn(move || {
            loop {
                let _ = faults.check(Step::Weather, weather.refresh());
                std::thread::park_timeout(EVERY);
            }
        });
    }

    fn sky(&self) -> Option<Sky> {
        lock(&self.seen).as_ref().filter(|(when, _)| when.elapsed() < TOO_OLD).map(|(_, sky)| sky.clone())
    }

    pub fn label(&self) -> String {
        self.sky().map_or_else(String::new, |now| format!("{}°  {}", now.degrees, now.sky.trim_start_matches("a ")))
    }

    pub fn sentence(&self) -> String {
        self.sky().as_ref().map_or_else(String::new, Sky::sentence)
    }

    pub fn report(&self) -> String {
        let Some(place) = lock(&self.place).clone() else {
            return "You don't know the weather, because nobody told you their town yet. If they want it, ask which town."
                .into();
        };
        let Some(now) = self.sky() else {
            return format!("You can't reach the weather for {} right now.", place.name);
        };
        let day = |day: &Day| format!("{} to {}, {}, {}% chance of rain", day.low, day.high, day.sky, day.rain);
        format!(
            "Weather in {}, in degrees {}: now {}, {}. Today {}. Tomorrow {}.",
            place.name,
            if place.fahrenheit { "Fahrenheit" } else { "Celsius" },
            now.degrees,
            now.sky,
            day(&now.today),
            day(&now.tomorrow)
        )
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    pub fn pretend(url: &str, asked: &[(&str, String)]) -> Result<Value> {
        let value = |name: &str| asked.iter().find(|(one, _)| *one == name).map(|(_, value)| value.clone());
        if url == TOWNS {
            let town = |region: &str, code: &str, latitude: f64| json!({"name": "Portland", "admin1": region, "country": "x", "country_code": code, "latitude": latitude, "longitude": 1.0});
            let known = value("name").is_some_and(|name| name == "Portland");
            return Ok(if known {
                json!({"results": [town("Oregon", "US", 45.0), town("Dorset", "GB", 50.0)]})
            } else {
                json!({})
            });
        }
        let warm = if value("temperature_unit").is_some_and(|unit| unit == "fahrenheit") { 54.4 } else { 12.4 };
        Ok(json!({"current": {"temperature_2m": warm, "weather_code": 61}, "daily": {
            "temperature_2m_max": [warm + 2.0, 9.0], "temperature_2m_min": [6.0, 5.0],
            "precipitation_probability_max": [80, 10], "weather_code": [61, 0]}}))
    }

    fn weather(folder: &tempfile::TempDir) -> Weather {
        Weather::open(folder.path().join("place.json"), Box::new(pretend)).unwrap()
    }

    #[test]
    fn he_learns_the_town_once_and_uses_its_own_degrees() {
        let folder = tempfile::tempdir().unwrap();
        let first = weather(&folder);
        assert!(first.report().contains("ask which town") && first.label().is_empty() && first.sentence().is_empty());
        first.move_to("Portland").unwrap();
        assert_eq!(first.label(), "54°  rain");
        first.move_to("Portland, Dorset").unwrap();
        let again = weather(&folder);
        again.refresh().unwrap();
        assert_eq!(again.label(), "12°  rain");
        assert_eq!(again.sentence(), "It's 12 degrees with rain, up to 14 today. Take an umbrella.");
        assert!(
            again.report().contains("Celsius: now 12, rain. Today 6 to 14")
                && again.report().contains("Tomorrow 5 to 9")
        );
    }

    #[test]
    fn an_unknown_town_changes_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let weather = weather(&folder);
        weather.move_to("Portland").unwrap();
        assert!(weather.move_to("Nowhere").unwrap_err().to_string().contains("Nowhere"));
        assert_eq!(weather.label(), "54°  rain");
    }

    #[test]
    fn a_broken_forecast_is_a_problem_and_not_a_made_up_number() {
        let empty = |_: &str, _: &[(&str, String)]| Ok(json!({"current": {}, "results": [{"name": "X"}]}));
        let folder = tempfile::tempdir().unwrap();
        let weather = Weather::open(folder.path().join("place.json"), Box::new(empty)).unwrap();
        assert!(weather.move_to("X").is_err() && weather.label().is_empty());
        assert!(Sky::read(&json!({"current": {"temperature_2m": 3}})).is_err());
    }
}
