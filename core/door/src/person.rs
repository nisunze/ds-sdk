//! A person as the product shows them, the same on every device and in every plugin that shows
//! people: their look and the name a person reads.
//!
//! A person's look is an animal and a ring colour, two choices made apart: every animal Unicode
//! draws as an emoji (one a species), each with its words in English and French, and a ring of
//! [`RINGS`]: [`ANIMALS`] times [`RINGS`] distinct looks. It is data only, the same on every device
//! and drawn by the device's own emoji font: no outside service, nothing to fetch.
//!
//! A look is never at random, and it never depends on who else is shown. A person's animal is
//! their own choice, else the first of their own order of the animals; their ring is the first of
//! their own order of the rings; both orders come from their identity alone ([`look`]). So a person
//! looks the same to every viewer, on every device and in every plugin, whoever else that viewer
//! holds, and a newcomer changes nobody's look. Two people may share an animal; their rings then
//! most often tell them apart. Each person ranks every animal and every ring by a hash of their
//! identity with it (rendezvous hashing).

use std::collections::BTreeMap;

/// An animal a person is shown as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Animal {
    /// Its id, the same in every language.
    pub id: &'static str,
    pub emoji: &'static str,
    pub en: &'static str,
    pub fr: &'static str,
}

impl Animal {
    /// Its name in the person's language (French when the language says so, else English).
    pub fn word(&self, language: &str) -> &'static str {
        if language.starts_with("fr") { self.fr } else { self.en }
    }
}

/// The ring a person's animal is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ring {
    /// Its id, the same in every language.
    pub id: &'static str,
    /// `#rrggbb`.
    pub color: &'static str,
    pub en: &'static str,
    pub fr: &'static str,
}

impl Ring {
    /// Its name in the person's language.
    pub fn word(&self, language: &str) -> &'static str {
        if language.starts_with("fr") { self.fr } else { self.en }
    }
}

/// How a person is shown: their animal in their ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub animal: &'static Animal,
    pub ring: &'static Ring,
}

impl Look {
    /// What a person reads of it: "Gorilla, blue ring", "Gorille, anneau bleu".
    pub fn said(&self, language: &str) -> String {
        if language.starts_with("fr") {
            format!("{}, anneau {}", self.animal.fr, self.ring.fr.to_lowercase())
        } else {
            format!("{}, {} ring", self.animal.en, self.ring.en.to_lowercase())
        }
    }
}

const fn a(id: &'static str, emoji: &'static str, en: &'static str, fr: &'static str) -> Animal {
    Animal { id, emoji, en, fr }
}

/// Every animal Unicode draws as one emoji, one a species (a face where Unicode has one, as it
/// reads best in a small ring), up to Emoji 13.1 so that the phones in the field draw them all;
/// sequences joined by zero-width joiners are left out, as an older font draws them as two. Pests
/// (cockroach, fly, mosquito, worm, microbe) are left out: nobody is shown as one unasked. An id
/// is never reused for another animal: a person's choice names it.
pub const ANIMALS: &[Animal] = &[
    // mammals
    a("monkey", "🐵", "Monkey", "Singe"),
    a("gorilla", "🦍", "Gorilla", "Gorille"),
    a("orangutan", "🦧", "Orangutan", "Orang-outan"),
    a("dog", "🐶", "Dog", "Chien"),
    a("wolf", "🐺", "Wolf", "Loup"),
    a("fox", "🦊", "Fox", "Renard"),
    a("raccoon", "🦝", "Raccoon", "Raton laveur"),
    a("cat", "🐱", "Cat", "Chat"),
    a("lion", "🦁", "Lion", "Lion"),
    a("tiger", "🐯", "Tiger", "Tigre"),
    a("leopard", "🐆", "Leopard", "Léopard"),
    a("horse", "🐴", "Horse", "Cheval"),
    a("unicorn", "🦄", "Unicorn", "Licorne"),
    a("zebra", "🦓", "Zebra", "Zèbre"),
    a("deer", "🦌", "Deer", "Cerf"),
    a("bison", "🦬", "Bison", "Bison"),
    a("cow", "🐮", "Cow", "Vache"),
    a("ox", "🐂", "Ox", "Bœuf"),
    a("water_buffalo", "🐃", "Water buffalo", "Buffle"),
    a("pig", "🐷", "Pig", "Cochon"),
    a("boar", "🐗", "Boar", "Sanglier"),
    a("ram", "🐏", "Ram", "Bélier"),
    a("sheep", "🐑", "Sheep", "Mouton"),
    a("goat", "🐐", "Goat", "Chèvre"),
    a("camel", "🐪", "Camel", "Dromadaire"),
    a("bactrian_camel", "🐫", "Bactrian camel", "Chameau"),
    a("llama", "🦙", "Llama", "Lama"),
    a("giraffe", "🦒", "Giraffe", "Girafe"),
    a("elephant", "🐘", "Elephant", "Éléphant"),
    a("mammoth", "🦣", "Mammoth", "Mammouth"),
    a("rhino", "🦏", "Rhinoceros", "Rhinocéros"),
    a("hippo", "🦛", "Hippopotamus", "Hippopotame"),
    a("mouse", "🐭", "Mouse", "Souris"),
    a("rat", "🐀", "Rat", "Rat"),
    a("hamster", "🐹", "Hamster", "Hamster"),
    a("rabbit", "🐰", "Rabbit", "Lapin"),
    a("chipmunk", "🐿️", "Chipmunk", "Tamia"),
    a("beaver", "🦫", "Beaver", "Castor"),
    a("hedgehog", "🦔", "Hedgehog", "Hérisson"),
    a("bat", "🦇", "Bat", "Chauve-souris"),
    a("bear", "🐻", "Bear", "Ours"),
    a("koala", "🐨", "Koala", "Koala"),
    a("panda", "🐼", "Panda", "Panda"),
    a("sloth", "🦥", "Sloth", "Paresseux"),
    a("otter", "🦦", "Otter", "Loutre"),
    a("skunk", "🦨", "Skunk", "Mouffette"),
    a("kangaroo", "🦘", "Kangaroo", "Kangourou"),
    a("badger", "🦡", "Badger", "Blaireau"),
    // birds
    a("turkey", "🦃", "Turkey", "Dinde"),
    a("chicken", "🐔", "Chicken", "Poule"),
    a("rooster", "🐓", "Rooster", "Coq"),
    a("chick", "🐤", "Chick", "Poussin"),
    a("bird", "🐦", "Bird", "Oiseau"),
    a("penguin", "🐧", "Penguin", "Manchot"),
    a("dove", "🕊️", "Dove", "Colombe"),
    a("eagle", "🦅", "Eagle", "Aigle"),
    a("duck", "🦆", "Duck", "Canard"),
    a("swan", "🦢", "Swan", "Cygne"),
    a("owl", "🦉", "Owl", "Hibou"),
    a("dodo", "🦤", "Dodo", "Dodo"),
    a("flamingo", "🦩", "Flamingo", "Flamant rose"),
    a("peacock", "🦚", "Peacock", "Paon"),
    a("parrot", "🦜", "Parrot", "Perroquet"),
    // amphibians and reptiles
    a("frog", "🐸", "Frog", "Grenouille"),
    a("crocodile", "🐊", "Crocodile", "Crocodile"),
    a("turtle", "🐢", "Turtle", "Tortue"),
    a("lizard", "🦎", "Lizard", "Lézard"),
    a("snake", "🐍", "Snake", "Serpent"),
    a("dragon", "🐲", "Dragon", "Dragon"),
    a("sauropod", "🦕", "Sauropod", "Sauropode"),
    a("t_rex", "🦖", "T-Rex", "Tyrannosaure"),
    // sea creatures
    a("whale", "🐳", "Whale", "Baleine"),
    a("dolphin", "🐬", "Dolphin", "Dauphin"),
    a("seal", "🦭", "Seal", "Phoque"),
    a("fish", "🐟", "Fish", "Poisson"),
    a("tropical_fish", "🐠", "Tropical fish", "Poisson tropical"),
    a("blowfish", "🐡", "Blowfish", "Poisson-globe"),
    a("shark", "🦈", "Shark", "Requin"),
    a("octopus", "🐙", "Octopus", "Pieuvre"),
    a("crab", "🦀", "Crab", "Crabe"),
    a("lobster", "🦞", "Lobster", "Homard"),
    a("shrimp", "🦐", "Shrimp", "Crevette"),
    a("squid", "🦑", "Squid", "Calmar"),
    // insects and their kin
    a("snail", "🐌", "Snail", "Escargot"),
    a("butterfly", "🦋", "Butterfly", "Papillon"),
    a("caterpillar", "🐛", "Caterpillar", "Chenille"),
    a("ant", "🐜", "Ant", "Fourmi"),
    a("bee", "🐝", "Bee", "Abeille"),
    a("beetle", "🪲", "Beetle", "Scarabée"),
    a("ladybird", "🐞", "Ladybird", "Coccinelle"),
    a("cricket", "🦗", "Cricket", "Grillon"),
    a("spider", "🕷️", "Spider", "Araignée"),
    a("scorpion", "🦂", "Scorpion", "Scorpion"),
];

const fn r(id: &'static str, color: &'static str, en: &'static str, fr: &'static str) -> Ring {
    Ring { id, color, en, fr }
}

/// The rings, each a colour a person tells from the others on a map, light or dark.
pub const RINGS: &[Ring] = &[
    r("red", "#dc2626", "Red", "Rouge"),
    r("orange", "#ea580c", "Orange", "Orange"),
    r("amber", "#d97706", "Amber", "Ambre"),
    r("yellow", "#ca8a04", "Yellow", "Jaune"),
    r("lime", "#65a30d", "Lime", "Citron vert"),
    r("green", "#16a34a", "Green", "Vert"),
    r("teal", "#0d9488", "Teal", "Sarcelle"),
    r("cyan", "#0891b2", "Cyan", "Cyan"),
    r("sky", "#0284c7", "Sky", "Ciel"),
    r("blue", "#2563eb", "Blue", "Bleu"),
    r("indigo", "#4f46e5", "Indigo", "Indigo"),
    r("violet", "#7c3aed", "Violet", "Violet"),
    r("purple", "#9333ea", "Purple", "Pourpre"),
    r("pink", "#db2777", "Pink", "Rose"),
    r("slate", "#475569", "Slate", "Ardoise"),
    r("brown", "#92400e", "Brown", "Brun"),
];

/// An animal id the set does not hold, refused by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownAnimal(pub String);

impl UnknownAnimal {
    /// The refusal as a person reads it.
    pub fn said(&self, language: &str) -> String {
        if language.starts_with("fr") {
            format!("Aucun animal ne s’appelle « {} ».", self.0)
        } else {
            format!("No animal is called “{}”.", self.0)
        }
    }
}

impl std::fmt::Display for UnknownAnimal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.said("en"))
    }
}

impl std::error::Error for UnknownAnimal {}

/// The animal of an id, or the id refused by name.
pub fn animal_of(id: &str) -> Result<&'static Animal, UnknownAnimal> {
    ANIMALS.iter().find(|animal| animal.id == id).ok_or_else(|| UnknownAnimal(id.to_owned()))
}

/// An identity as it is compared: case and outer spaces aside.
fn key(identity: &str) -> String {
    identity.trim().to_ascii_lowercase()
}

/// Where a person ranks one thing: a hash of their key with its id (FNV-1a 64, then splitmix64's
/// finalizer to spread it). Not for secrets: it only has to be the same on every device, and it
/// needs no dependency, so the door every plugin links stays as small as it is.
fn rank(key: &str, what: &str, id: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.bytes().chain([0]).chain(what.bytes()).chain([0]).chain(id.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash = (hash ^ (hash >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    hash = (hash ^ (hash >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    hash ^ (hash >> 31)
}

/// A person's own order of the animals or of the rings, best first.
fn order(key: &str, what: &str, ids: impl Iterator<Item = (usize, &'static str)>) -> Vec<usize> {
    let mut ranked: Vec<(u64, usize)> = ids.map(|(index, id)| (rank(key, what, id), index)).collect();
    ranked.sort_unstable();
    ranked.into_iter().map(|(_, index)| index).collect()
}

fn animals_of(key: &str) -> Vec<usize> {
    order(key, "animal", ANIMALS.iter().enumerate().map(|(index, animal)| (index, animal.id)))
}

fn rings_of(key: &str) -> Vec<usize> {
    order(key, "ring", RINGS.iter().enumerate().map(|(index, ring)| (index, ring.id)))
}

/// A person's look alone, with no project around them: the first of their animals and their rings.
pub fn look(identity: &str) -> Look {
    let key = key(identity);
    Look { animal: &ANIMALS[animals_of(&key)[0]], ring: &RINGS[rings_of(&key)[0]] }
}

/// The looks of a project's people: each person's own look, with their own choice of animal where
/// they made one. Nobody's look depends on who else is in the cast, so a person has the same look in
/// any cast as alone, whatever the order or the spelling they are given in.
#[derive(Clone, Debug, Default)]
pub struct Cast {
    looks: BTreeMap<String, Look>,
}

impl Cast {
    /// The cast of `people`, where `chosen` gives a person's own choice of animal by identity. A
    /// choice of an animal the set does not hold (one taken out since) is no choice.
    pub fn of<'a>(people: impl IntoIterator<Item = &'a str>, chosen: &BTreeMap<String, String>) -> Cast {
        let chosen: BTreeMap<String, &'static Animal> = chosen
            .iter()
            .filter_map(|(person, id)| Some((key(person), ANIMALS.iter().find(|animal| animal.id == id)?)))
            .collect();
        let looks = people
            .into_iter()
            .map(key)
            .filter(|person| !person.is_empty())
            .chain(chosen.keys().cloned())
            .map(|person| {
                let own = look(&person);
                let animal = chosen.get(&person).copied().unwrap_or(own.animal);
                (person, Look { animal, ring: own.ring })
            })
            .collect();
        Cast { looks }
    }

    /// A person's look: theirs in the cast, else their own look alone.
    pub fn look(&self, identity: &str) -> Look {
        self.looks.get(&key(identity)).copied().unwrap_or_else(|| look(identity))
    }
}

/// The name a person reads for an identity: an email's local part as words ("ana.engineer@…" is
/// "Ana Engineer"), a subject as it is; "Editor" for none.
pub fn display_name(identity: &str) -> String {
    let trimmed = identity.trim();
    if trimmed.is_empty() {
        return "Editor".to_owned();
    }
    let local = trimmed.split('@').next().unwrap_or(trimmed);
    let words: Vec<String> = local
        .split(['.', '_', '-', '+'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() { trimmed.to_owned() } else { words.join(" ") }
}
