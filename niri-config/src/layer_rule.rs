use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::appearance::{BackgroundEffectRule, BlockOutFrom, CornerRadius, ShadowRule};
use crate::utils::RegexEq;
use crate::window_rule::PopupsRule;

fn deserialize_match_list<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<Match>, D::Error> {
    struct MatchListVisitor;

    impl<'de> Visitor<'de> for MatchListVisitor {
        type Value = Vec<Match>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a match table or a list of match tables")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut rv = Vec::new();
            while let Some(item) = seq.next_element::<Match>()? {
                rv.push(item);
            }
            Ok(rv)
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
            let one = Match::deserialize(de::value::MapAccessDeserializer::new(map))?;
            Ok(vec![one])
        }
    }

    deserializer.deserialize_any(MatchListVisitor)
}

fn deserialize_opt_layer<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<niri_ipc::Layer>, D::Error> {
    let opt = Option::<String>::deserialize(deserializer)?;
    opt.map(|s| s.parse::<niri_ipc::Layer>().map_err(de::Error::custom))
        .transpose()
}

#[derive(knuffel::Decode, Deserialize, Debug, Default, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct LayerRule {
    #[knuffel(children(name = "match"))]
    #[serde(default, alias = "match", deserialize_with = "deserialize_match_list")]
    pub matches: Vec<Match>,
    #[knuffel(children(name = "exclude"))]
    #[serde(default, alias = "exclude", deserialize_with = "deserialize_match_list")]
    pub excludes: Vec<Match>,

    #[knuffel(child, unwrap(argument))]
    pub opacity: Option<f32>,
    #[knuffel(child)]
    pub block_out_from: Option<BlockOutFrom>,
    #[knuffel(child, default)]
    pub shadow: ShadowRule,
    #[knuffel(child)]
    pub geometry_corner_radius: Option<CornerRadius>,
    #[knuffel(child, unwrap(argument))]
    pub place_within_backdrop: Option<bool>,
    #[knuffel(child, unwrap(argument))]
    pub focus_on_type_in_overview: Option<bool>,
    #[knuffel(child, unwrap(argument))]
    pub baba_is_float: Option<bool>,
    #[knuffel(child, default)]
    pub background_effect: BackgroundEffectRule,
    #[knuffel(child, default)]
    pub popups: PopupsRule,
}

#[derive(knuffel::Decode, Deserialize, Debug, Default, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Match {
    #[knuffel(property, str)]
    pub namespace: Option<RegexEq>,
    #[knuffel(property)]
    pub at_startup: Option<bool>,
    #[knuffel(property, str)]
    #[serde(default, deserialize_with = "deserialize_opt_layer")]
    pub layer: Option<niri_ipc::Layer>,
}
