use crate::computer::is_the_robot;
use crate::settings;
use anyhow::Result;
use clank_motion::Fit;
use jiff::civil::Time;
use std::path::{Path, PathBuf};

pub const HOME: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

pub const CODER: &str = "coder";

#[derive(Clone, PartialEq, Eq)]
pub struct Key(String);

impl Key {
    pub fn new(words: impl Into<String>) -> Self {
        Self(words.into())
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }

    pub fn bearer(&self) -> String {
        format!("Bearer {}", self.0)
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        out.write_str("a hidden key")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Grok,
    OpenAi,
    Claude,
    Own,
    Demo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnAi {
    pub name: String,
    pub url: String,
    pub model: String,
    pub key: Option<Key>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BotLink {
    pub name: String,
    pub url: String,
    pub key: Key,
    pub owner: Option<String>,
}

impl BotLink {
    pub fn coder(owner: &str) -> Self {
        Self { name: CODER.into(), url: String::new(), key: Key::new(""), owner: Some(owner.into()) }
    }

    pub fn is_coder(&self) -> bool {
        self.url.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HouseLink {
    pub url: String,
    pub key: Key,
    pub devices: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GadgetLink {
    pub name: String,
    pub url: String,
    pub key: Option<Key>,
    pub tools: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FriendLink {
    pub name: String,
    pub url: String,
    pub key: Key,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoderPlace {
    pub folder: PathBuf,
    pub with: String,
    pub robot: Option<String>,
}

#[derive(Default)]
pub struct Settings(Vec<(String, String)>);

impl Settings {
    pub fn parse(text: &str) -> Self {
        let pairs = text.lines().filter(|line| !line.trim_start().starts_with('#'));
        Self(
            pairs
                .filter_map(|line| line.split_once('='))
                .map(|(name, value)| (name.trim().into(), value.trim().trim_matches(['"', '\'']).into()))
                .collect(),
        )
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        let found = self.0.iter().rev().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str()).filter(|value| !value.is_empty())
    }

    fn house(&self) -> Option<HouseLink> {
        let devices = self.get("CLANK_HOUSE_DEVICES")?.split(',').map(|device| device.trim().to_owned()).collect();
        Some(HouseLink {
            url: self.get("CLANK_HOUSE_URL")?.into(),
            key: Key::new(self.get("CLANK_HOUSE_KEY")?),
            devices,
        })
    }

    fn addresses<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = (&'a str, String, &'a str)> {
        self.0.iter().filter_map(move |(setting, _)| {
            let middle = setting.strip_prefix(kind)?.strip_suffix("_URL")?;
            Some((middle, middle.to_lowercase().replace('_', " "), self.get(setting)?))
        })
    }

    fn gadgets(&self) -> Vec<GadgetLink> {
        let found = self.addresses("CLANK_GADGET_").map(|(middle, name, url)| {
            let tools = self.get(&format!("CLANK_GADGET_{middle}_TOOLS")).unwrap_or_default().split(',');
            let tools = tools.map(str::trim).filter(|tool| !tool.is_empty()).map(str::to_owned).collect();
            GadgetLink {
                name,
                url: url.into(),
                key: self.get(&format!("CLANK_GADGET_{middle}_KEY")).map(Key::new),
                tools,
            }
        });
        found.collect()
    }

    fn friends(&self) -> Vec<FriendLink> {
        let found = self.addresses("CLANK_FRIEND_").filter_map(|(middle, name, url)| {
            let key = Key::new(self.get(&format!("CLANK_FRIEND_{middle}_KEY"))?);
            Some(FriendLink { name, url: url.into(), key })
        });
        found.collect()
    }

    fn coder(&self) -> Option<CoderPlace> {
        Some(CoderPlace {
            folder: self.get("CLANK_CODER_FOLDER")?.into(),
            with: self.get("CLANK_CODER_WITH").unwrap_or("claude").into(),
            robot: self.get("CLANK_CODER_ROBOT").map(str::to_owned),
        })
    }

    fn bots(&self) -> Vec<BotLink> {
        let named = self.0.iter().filter_map(|(name, url)| {
            let middle = name.strip_prefix("GROK_BOT_")?.strip_suffix("_URL")?;
            let key = self.get(&format!("GROK_BOT_{middle}_KEY"))?;
            let owner = self.get(&format!("GROK_BOT_{middle}_OWNER")).map(str::to_owned);
            let name = match middle {
                "WEBHOOK" => "grok bot".into(),
                other => other.to_lowercase().replace('_', " "),
            };
            (!url.is_empty()).then(|| BotLink { name, url: url.clone(), key: Key::new(key), owner })
        });
        let coder = self.get("CLANK_CODER_OWNER").map(BotLink::coder);
        let is_kept = |bot: &BotLink| coder.is_none() || !bot.name.eq_ignore_ascii_case(CODER);
        named.filter(is_kept).chain(coder.clone()).collect()
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub home: PathBuf,
    pub provider: Provider,
    pub model: Option<String>,
    pub grok_key: Option<Key>,
    pub openai_key: Option<Key>,
    pub claude_key: Option<Key>,
    pub own: Option<OwnAi>,
    pub bots: Vec<BotLink>,
    pub coder: Option<CoderPlace>,
    pub house: Option<HouseLink>,
    pub gadgets: Vec<GadgetLink>,
    pub friends: Vec<FriendLink>,
    pub visitors: bool,
    pub visitors_port: u16,
    pub phone_screen: bool,
    pub phone_port: u16,
    pub stackchan: bool,
    pub stackchan_port: u16,
    pub character: String,
    pub voice: Option<String>,
    pub port: u16,
    pub link_port: u16,
    pub wake: bool,
    pub chat: bool,
    pub follow: bool,
    pub finds_talker: bool,
    pub notice: bool,
    pub lively: bool,
    pub quiet: Option<(Time, Time)>,
    pub screen_flipped: bool,
    pub camera_flipped: bool,
    pub motors_port: Option<String>,
    pub neck: Fit,
}

fn hours(words: &str) -> Option<(Time, Time)> {
    let (from, to) = words.split_once('-')?;
    Some((from.trim().parse().ok()?, to.trim().parse().ok()?))
}

impl Config {
    pub fn load(home: &Path) -> Result<Self> {
        let mut settings = Settings::parse(&settings::read(&home.join(".env"))?);
        settings.0.extend(std::env::vars().filter(|(_, value)| !value.is_empty()));
        Ok(Self::from_settings(home, &settings))
    }

    pub fn from_settings(home: &Path, settings: &Settings) -> Self {
        let owned = |name: &str| settings.get(name).map(str::to_owned);
        let key = |name: &str| settings.get(name).map(Key::new);
        let port = |name: &str, usual| settings.get(name).and_then(|value| value.parse().ok()).unwrap_or(usual);
        let (grok_key, openai_key, claude_key) = (key("XAI_API_KEY"), key("OPENAI_API_KEY"), key("ANTHROPIC_API_KEY"));
        let on = |name: &str, usual: bool| settings.get(name).map_or(usual, |value| value.eq_ignore_ascii_case("on"));
        let degrees = |name: &str| settings.get(name).and_then(|value| value.parse().ok()).unwrap_or(0.0);
        let wanted = settings.get("CLANK_AI").unwrap_or("grok").to_lowercase();
        let stackchan = settings.get("CLANK_STACKCHAN").is_some_and(|value| !value.eq_ignore_ascii_case("off"));
        let own = settings.get("CLANK_OWN_URL").zip(settings.get("CLANK_OWN_MODEL")).map(|(url, model)| OwnAi {
            name: settings.get("CLANK_OWN_NAME").unwrap_or("my own AI").into(),
            url: url.into(),
            model: model.into(),
            key: key("CLANK_OWN_KEY"),
        });
        let ready = [
            ("grok", Provider::Grok, grok_key.is_some()),
            ("openai", Provider::OpenAi, openai_key.is_some()),
            ("claude", Provider::Claude, claude_key.is_some()),
            ("own", Provider::Own, own.is_some()),
            ("demo", Provider::Demo, true),
        ];
        let wanted = if wanted == "chatgpt" { "openai".into() } else { wanted };
        let chosen = ready.iter().find(|(name, _, ready)| *ready && *name == wanted);
        let provider = chosen.or_else(|| ready.iter().find(|(_, _, ready)| *ready)).map_or(Provider::Demo, |one| one.1);
        Self {
            home: home.into(),
            provider,
            model: owned("CLANK_MODEL"),
            grok_key,
            openai_key,
            claude_key,
            own,
            bots: settings.bots(),
            coder: settings.coder(),
            house: settings.house(),
            gadgets: settings.gadgets(),
            friends: settings.friends(),
            visitors: on("CLANK_VISITORS", false),
            visitors_port: port("CLANK_VISITORS_PORT", 8768),
            phone_screen: on("CLANK_PHONE_SCREEN", false),
            phone_port: port("CLANK_PHONE_PORT", 8767),
            stackchan,
            stackchan_port: port("CLANK_STACKCHAN_PORT", 8769),
            character: owned("CLANK_CHARACTER").unwrap_or_else(|| "clank".into()),
            voice: owned("CLANK_VOICE"),
            port: port("CLANK_PORT", 8765),
            link_port: port("CLANK_LINK_PORT", 8766),
            wake: !stackchan && on("CLANK_WAKE", true),
            chat: on("CLANK_CHAT", true),
            follow: !stackchan && on("CLANK_FOLLOW", is_the_robot()),
            finds_talker: on("CLANK_FIND_TALKER", false),
            notice: !stackchan && on("CLANK_NOTICE", is_the_robot()),
            lively: on("CLANK_LIVELY", true),
            quiet: settings.get("CLANK_QUIET").and_then(hours),
            screen_flipped: on("CLANK_SCREEN_FLIPPED", is_the_robot()),
            camera_flipped: on("CLANK_CAMERA_FLIPPED", false),
            motors_port: owned("CLANK_MOTORS_PORT"),
            neck: Fit {
                pan_zero: degrees("CLANK_PAN_ZERO"),
                tilt_zero: degrees("CLANK_TILT_ZERO"),
                pan_backwards: on("CLANK_PAN_BACKWARDS", false),
                tilt_backwards: on("CLANK_TILT_BACKWARDS", false),
            },
        }
    }

    pub fn ai_name(&self, provider: Provider) -> String {
        match provider {
            Provider::Grok => "Grok".into(),
            Provider::OpenAi => "ChatGPT".into(),
            Provider::Claude => "Claude".into(),
            Provider::Own => self.own.as_ref().map(|own| own.name.clone()).unwrap_or_default(),
            Provider::Demo => "Demo".into(),
        }
    }

    pub fn data(&self, name: &str) -> PathBuf {
        self.home.join("data").join(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(text: &str) -> Config {
        Config::from_settings(Path::new("."), &Settings::parse(text))
    }

    #[test]
    fn no_key_means_demo() {
        assert_eq!(config("CLANK_AI=grok\nXAI_API_KEY=\n").provider, Provider::Demo);
        assert_eq!(config("CLANK_AI=grok\nXAI_API_KEY=\"abc\"\n").provider, Provider::Grok);
        assert_eq!(config("# XAI_API_KEY=abc\n").provider, Provider::Demo);
        assert_eq!(config("CLANK_AI=demo\nXAI_API_KEY=abc\n").provider, Provider::Demo);
    }

    #[test]
    fn any_one_key_is_enough() {
        for (key, provider) in [
            ("OPENAI_API_KEY=k", Provider::OpenAi),
            ("ANTHROPIC_API_KEY=k", Provider::Claude),
            ("CLANK_OWN_URL=http://localhost:11434/v1\nCLANK_OWN_MODEL=llama", Provider::Own),
        ] {
            assert_eq!(config(key).provider, provider);
            assert_eq!(config(&format!("CLANK_AI=grok\n{key}")).provider, provider);
        }
        assert_eq!(config("CLANK_AI=ChatGPT\nXAI_API_KEY=k\nOPENAI_API_KEY=k").provider, Provider::OpenAi);
    }

    #[test]
    fn keys_cannot_be_printed_by_accident() {
        let set = config("XAI_API_KEY=very-secret\nGROK_BOT_INBOX_URL=https://x\nGROK_BOT_INBOX_KEY=also-secret\n");
        assert!(set.grok_key.as_ref().is_some_and(|key| key.reveal() == "very-secret"));
        assert!(!format!("{set:?}").contains("secret"));
    }

    #[test]
    fn the_neck_and_switches_read_plain_words() {
        let set = config("CLANK_PAN_ZERO=-3.5\nCLANK_TILT_BACKWARDS=ON\nCLANK_CHAT=Off\n");
        assert_eq!(set.neck, Fit { pan_zero: -3.5, tilt_backwards: true, ..Fit::default() });
        assert!(!set.chat && config("").chat);
        assert!(config("CLANK_FIND_TALKER=on").finds_talker && !config("").finds_talker);
    }

    #[test]
    fn a_new_settings_file_keeps_the_camera_off_and_the_face_upright_except_on_the_robot() {
        for text in ["", include_str!("../../../.env.example")] {
            let set = config(text);
            assert_eq!([set.follow, set.notice, set.screen_flipped], [is_the_robot(); 3]);
        }
    }

    #[test]
    fn with_a_stackchan_he_never_listens_for_his_name_or_watches() {
        let set = config("CLANK_WAKE=on\nCLANK_FOLLOW=on\nCLANK_NOTICE=on\nCLANK_STACKCHAN=on\n");
        assert_eq!([set.stackchan, set.wake, set.follow, set.notice, set.chat], [true, false, false, false, true]);
        for text in ["", "CLANK_STACKCHAN=\n", "CLANK_STACKCHAN=Off\n"] {
            assert!(!config(text).stackchan && config(text).wake, "{text}");
        }
        for word in ["yes", "true", "1", "ON", "on # my robot", "of"] {
            let set = config(&format!("CLANK_STACKCHAN={word}\n"));
            assert!(set.stackchan && !set.wake, "{word} opens the computer's own microphone");
        }
    }

    #[test]
    fn a_home_needs_an_address_a_key_and_devices() {
        let whole = "CLANK_HOUSE_URL=u\nCLANK_HOUSE_KEY=hidden-one\nCLANK_HOUSE_DEVICES=light.desk, fan.big\n";
        assert_eq!(config(whole).house.unwrap().devices, ["light.desk", "fan.big"]);
        assert!(!format!("{:?}", config(whole)).contains("hidden-one"));
        assert_eq!(config(&whole.replace("CLANK_HOUSE_KEY", "X")).house, None);
    }

    #[test]
    fn gadgets_and_friends_are_read_by_name_and_keep_their_keys_hidden() {
        let set = config(
            "CLANK_GADGET_COFFEE_BAR_URL=u\nCLANK_GADGET_COFFEE_BAR_TOOLS=brew, status,\nCLANK_GADGET_TV_URL=\n\
CLANK_FRIEND_PIP_URL=v\nCLANK_FRIEND_PIP_KEY=hidden-one\nCLANK_FRIEND_LOST_URL=w\n",
        );
        assert_eq!((set.gadgets.len(), set.gadgets[0].name.as_str()), (1, "coffee bar"));
        assert_eq!((&set.gadgets[0].key, set.gadgets[0].tools.join(" ")), (&None, "brew status".into()));
        assert_eq!(set.friends.iter().map(|friend| friend.name.as_str()).collect::<Vec<_>>(), ["pip"]);
        assert!(!set.visitors && !format!("{set:?}").contains("hidden-one"));
    }

    #[test]
    fn only_complete_bots_are_connected_in_order() {
        let found = config(
            "GROK_BOT_WEBHOOK_URL=\nGROK_BOT_WEBHOOK_KEY=\nGROK_BOT_MY_INBOX_URL=u\nGROK_BOT_MY_INBOX_KEY=k\nGROK_BOT_FINANCE_URL=v\nGROK_BOT_FINANCE_KEY=l\nGROK_BOT_LOST_URL=w\nGROK_BOT_FINANCE_OWNER=Sam\n",
        );
        let names: Vec<_> = found.bots.iter().map(|bot| bot.name.as_str()).collect();
        assert_eq!(names, ["my inbox", "finance"]);
        assert_eq!((&found.bots[0].owner, found.bots[1].owner.as_deref()), (&None, Some("Sam")));
    }

    #[test]
    fn the_coder_is_there_only_with_an_owner_and_no_other_bot_takes_its_name() {
        let grok = "GROK_BOT_CODER_URL=u\nGROK_BOT_CODER_KEY=k\n";
        let coders = |text: &str| config(text).bots.iter().map(BotLink::is_coder).collect::<Vec<_>>();
        assert_eq!((coders(""), coders("CLANK_CODER_OWNER=\n")), (vec![], vec![]));
        assert_eq!(coders(grok), [false], "a Grok Bot of that name goes on as before");
        let both = config(&format!("{grok}CLANK_CODER_OWNER=Sam\n")).bots;
        assert_eq!(both, [BotLink::coder("Sam")]);
    }

    #[test]
    fn the_helper_needs_a_folder_and_uses_claude_on_the_same_computer_unless_told_otherwise() {
        assert_eq!(config("CLANK_CODER_WITH=claude\n").coder, None);
        let place = |with: &str, robot: Option<&str>| {
            Some(CoderPlace { folder: "/work".into(), with: with.into(), robot: robot.map(str::to_owned) })
        };
        assert_eq!(config("CLANK_CODER_FOLDER=/work\n").coder, place("claude", None));
        let all = "CLANK_CODER_FOLDER=/work\nCLANK_CODER_WITH=/bin/agent {task}\nCLANK_CODER_ROBOT=clank-coder\n";
        assert_eq!(config(all).coder, place("/bin/agent {task}", Some("clank-coder")));
    }
}
