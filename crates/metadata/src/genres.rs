use crate::model::GenreInfo;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Genre {
    Electronic,
    House,
    Techno,
    DrumAndBass,
    Ambient,
    HipHop,
    Rnb,
    Jazz,
    Blues,
    Rock,
    Metal,
    Punk,
    Pop,
    Folk,
    Country,
    Soul,
    Funk,
    Disco,
    Classical,
    Reggae,
    Latin,
    World,
    Soundtrack,
    Unknown,
}

impl Genre {
    pub const ALL: [Genre; 24] = [
        Genre::Electronic,
        Genre::House,
        Genre::Techno,
        Genre::DrumAndBass,
        Genre::Ambient,
        Genre::HipHop,
        Genre::Rnb,
        Genre::Jazz,
        Genre::Blues,
        Genre::Rock,
        Genre::Metal,
        Genre::Punk,
        Genre::Pop,
        Genre::Folk,
        Genre::Country,
        Genre::Soul,
        Genre::Funk,
        Genre::Disco,
        Genre::Classical,
        Genre::Reggae,
        Genre::Latin,
        Genre::World,
        Genre::Soundtrack,
        Genre::Unknown,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Genre::Electronic => "electronic",
            Genre::House => "house",
            Genre::Techno => "techno",
            Genre::DrumAndBass => "drum-and-bass",
            Genre::Ambient => "ambient",
            Genre::HipHop => "hip-hop",
            Genre::Rnb => "rnb",
            Genre::Jazz => "jazz",
            Genre::Blues => "blues",
            Genre::Rock => "rock",
            Genre::Metal => "metal",
            Genre::Punk => "punk",
            Genre::Pop => "pop",
            Genre::Folk => "folk",
            Genre::Country => "country",
            Genre::Soul => "soul",
            Genre::Funk => "funk",
            Genre::Disco => "disco",
            Genre::Classical => "classical",
            Genre::Reggae => "reggae",
            Genre::Latin => "latin",
            Genre::World => "world",
            Genre::Soundtrack => "soundtrack",
            Genre::Unknown => "unknown",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Genre::Electronic => "Electronic",
            Genre::House => "House",
            Genre::Techno => "Techno",
            Genre::DrumAndBass => "Drum & Bass",
            Genre::Ambient => "Ambient",
            Genre::HipHop => "Hip-Hop",
            Genre::Rnb => "R&B",
            Genre::Jazz => "Jazz",
            Genre::Blues => "Blues",
            Genre::Rock => "Rock",
            Genre::Metal => "Metal",
            Genre::Punk => "Punk",
            Genre::Pop => "Pop",
            Genre::Folk => "Folk",
            Genre::Country => "Country",
            Genre::Soul => "Soul",
            Genre::Funk => "Funk",
            Genre::Disco => "Disco",
            Genre::Classical => "Classical",
            Genre::Reggae => "Reggae",
            Genre::Latin => "Latin",
            Genre::World => "World",
            Genre::Soundtrack => "Soundtrack",
            Genre::Unknown => "Unknown",
        }
    }

    pub fn taxonomy() -> Vec<GenreInfo> {
        Self::ALL
            .iter()
            .map(|genre| GenreInfo {
                id: genre.id().to_string(),
                label: genre.label().to_string(),
            })
            .collect()
    }
}

const GENRE_ALIASES: &[(Genre, &str)] = &[
    (
        Genre::Electronic,
        "electronic,electronica,dance,electro,edm,idm,downtempo,trip hop,breakbeat,breaks,dubstep,trance,psytrance,hardstyle,chillwave,synthwave,future bass,glitch,bass music",
    ),
    (
        Genre::House,
        "house,deep house,tech house,progressive house,electro house,acid house,afro house,minimal house,funky house,tribal house",
    ),
    (
        Genre::Techno,
        "techno,minimal techno,hard techno,dub techno,industrial techno,detroit techno,acid techno,melodic techno",
    ),
    (
        Genre::DrumAndBass,
        "drum bass,drum and bass,dnb,d b,drum n bass,jungle,liquid funk,neurofunk,breakcore,jump up",
    ),
    (
        Genre::Ambient,
        "ambient,drone,chillout,chill out,new age,dark ambient,field recording",
    ),
    (
        Genre::HipHop,
        "hip hop,rap,trap,drill,grime,boom bap,gangsta rap,conscious hip hop,east coast hip hop,west coast hip hop,crunk,phonk,lo fi hip hop",
    ),
    (
        Genre::Rnb,
        "r b,rnb,rhythm and blues,rhythm blues,contemporary r b,neo soul,quiet storm",
    ),
    (
        Genre::Jazz,
        "jazz,smooth jazz,bebop,bop,cool jazz,jazz fusion,fusion,acid jazz,swing,big band,free jazz,hard bop",
    ),
    (
        Genre::Blues,
        "blues,delta blues,electric blues,chicago blues,blues rock",
    ),
    (
        Genre::Rock,
        "rock,alternative,alternative rock,alt rock,indie,indie rock,classic rock,hard rock,progressive rock,prog rock,psychedelic rock,psych rock,garage rock,post rock,shoegaze,grunge,glam rock,soft rock,arena rock,britpop,rock and roll,rock n roll",
    ),
    (
        Genre::Metal,
        "metal,heavy metal,death metal,black metal,thrash metal,doom metal,power metal,metalcore,deathcore,sludge metal,speed metal,symphonic metal,industrial metal,nu metal",
    ),
    (
        Genre::Punk,
        "punk,pop punk,punk rock,hardcore punk,post punk,emo,screamo,crust punk,ska punk",
    ),
    (
        Genre::Pop,
        "pop,synthpop,synth pop,dance pop,indie pop,dream pop,k pop,j pop,power pop,electropop,electro pop,europop,euro pop,top 40,chart pop,bubblegum pop",
    ),
    (
        Genre::Folk,
        "folk,singer songwriter,acoustic,acoustic folk,indie folk,americana,bluegrass,celtic,traditional folk,folk rock,contemporary folk,freak folk",
    ),
    (
        Genre::Country,
        "country,outlaw country,modern country,country pop,alt country,country rock",
    ),
    (
        Genre::Soul,
        "soul,motown,northern soul,gospel,southern soul,deep soul",
    ),
    (
        Genre::Funk,
        "funk,p funk,funk rock,electro funk,g funk,synth funk",
    ),
    (
        Genre::Disco,
        "disco,nu disco,italo disco,euro disco,space disco,boogie",
    ),
    (
        Genre::Classical,
        "classical,baroque,romantic,romantic classical,opera,orchestral,chamber music,symphony,contemporary classical,choral,piano",
    ),
    (
        Genre::Reggae,
        "reggae,roots reggae,dub,dancehall,ska,rocksteady,ragga",
    ),
    (
        Genre::Latin,
        "latin,salsa,merengue,bachata,reggaeton,cumbia,bossa nova,samba,latin pop,mpb,tango",
    ),
    (
        Genre::World,
        "world,world music,afrobeat,afrobeats,afro beat,afro pop,ethnic,global,klezmer,flamenco,fado,qawwali,bollywood,bhangra,highlife,soukous,desi,arabic",
    ),
    (
        Genre::Soundtrack,
        "soundtrack,ost,film score,movie score,score,original soundtrack,tv soundtrack,stage screen,musical,musical theatre,musical theater,video game music,game soundtrack,anime soundtrack",
    ),
    (
        Genre::Unknown,
        "unknown,other,unspecified,misc,miscellaneous,none,unclassified",
    ),
];

fn normalize_key(input: &str) -> String {
    let folded: String = input
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect();
    let mut tokens = Vec::new();
    for token in folded.split(|c: char| !c.is_alphanumeric()) {
        if !token.is_empty() {
            tokens.push(token);
        }
    }
    tokens.join(" ")
}

fn map_key(key: &str) -> Option<Genre> {
    if key.is_empty() {
        return None;
    }
    for (genre, aliases) in GENRE_ALIASES {
        if aliases.split(',').any(|alias| alias == key) {
            return Some(*genre);
        }
    }
    None
}

pub fn map_genre(value: &str) -> Genre {
    let key = normalize_key(value);
    if let Some(genre) = map_key(&key) {
        return genre;
    }
    if value.contains(['/', ';', '|', ',']) {
        for part in value.split(['/', ';', '|', ',']) {
            if let Some(genre) = map_key(&normalize_key(part)) {
                return genre;
            }
        }
    }
    Genre::Unknown
}

pub fn map_genres(values: &[String]) -> Genre {
    let mut counts: HashMap<Genre, usize> = HashMap::new();
    let mut order: Vec<Genre> = Vec::new();
    for value in values {
        let genre = map_genre(value);
        if genre == Genre::Unknown {
            continue;
        }
        if !counts.contains_key(&genre) {
            order.push(genre);
        }
        *counts.entry(genre).or_insert(0) += 1;
    }
    let mut best: Option<(Genre, usize)> = None;
    for genre in order {
        let count = counts.get(&genre).copied().unwrap_or(0);
        if best.is_none_or(|(_, best_count)| count > best_count) {
            best = Some((genre, count));
        }
    }
    best.map(|(genre, _)| genre).unwrap_or(Genre::Unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_are_normalized_and_cover_taxonomy() {
        for (index, (genre, aliases)) in GENRE_ALIASES.iter().enumerate() {
            assert_eq!(*genre, Genre::ALL[index]);
            for alias in aliases.split(',') {
                assert_eq!(alias, normalize_key(alias), "alias not normalized");
            }
        }
        assert_eq!(GENRE_ALIASES.len(), Genre::ALL.len());
    }
}
