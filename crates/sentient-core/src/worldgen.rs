//! Seeded procedural world generation.

use crate::map::{Decor, DecorItem, Facing, Lot, Tile, TileMap, BLOCK, PITCH};
use crate::model::*;
use crate::rng::{hash3, Rng};
use crate::time::{START_TICK, TICKS_PER_DAY};
use crate::world::{World, WorldConfig, SCHEMA_VERSION};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const FIRST_NAMES: &[&str] = &[
    "Ada", "Amara", "Anika", "Arlo", "Asha", "Basil", "Bea", "Bram", "Cai", "Calla", "Cyrus", "Dalia", "Dev", "Edda", "Elio", "Esme",
    "Ezra", "Farah", "Felix", "Freya", "Gideon", "Greta", "Hana", "Hugo", "Idris", "Ines", "Iris", "Jalen", "Juno", "Kai", "Kenji", "Lark",
    "Leila", "Lena", "Linus", "Mae", "Malik", "Mara", "Mateo", "Mila", "Nadia", "Nico", "Noor", "Odette", "Omar", "Orla", "Otto", "Pia",
    "Priya", "Quinn", "Rafa", "Rhea", "Rohan", "Rosa", "Rumi", "Sami", "Sana", "Silas", "Soren", "Suki", "Tamsin", "Teo", "Thea", "Tobias",
    "Uma", "Vera", "Viktor", "Wren", "Xavi", "Yara", "Yusuf", "Zadie", "Zane", "Zora", "Anouk", "Bodhi", "Ciel", "Dina", "Emeka", "Fen",
    "Gus", "Halle", "Ivo", "Jun", "Kira", "Lior", "Moss", "Nell", "Oren", "Pax", "Remy", "Saoirse", "Tove", "Ulla", "Wim", "Yuki",
];

pub const LAST_NAMES: &[&str] = &[
    "Abara",
    "Ashby",
    "Bellweather",
    "Brandt",
    "Castell",
    "Chandra",
    "Corvin",
    "Dahl",
    "Delacroix",
    "Ekwueme",
    "Ferro",
    "Fairley",
    "Gallo",
    "Greaves",
    "Halloran",
    "Haddad",
    "Ibarra",
    "Iwata",
    "Jansen",
    "Kaur",
    "Kowal",
    "Lindqvist",
    "Lowell",
    "Marchetti",
    "Mbeki",
    "Moreau",
    "Nakamura",
    "Novak",
    "Okafor",
    "Orwell",
    "Pell",
    "Quintero",
    "Rasmussen",
    "Reyes",
    "Rowan",
    "Saito",
    "Sorensen",
    "Tamura",
    "Thorne",
    "Underhill",
    "Varga",
    "Vance",
    "Whitlock",
    "Wexley",
    "Yilmaz",
    "Zeller",
    "Abbott",
    "Barros",
    "Crane",
    "Duarte",
    "Everly",
    "Finch",
    "Grove",
    "Hale",
    "Ito",
    "Kepler",
    "Lund",
    "Merrow",
    "Nash",
    "Oyelaran",
    "Petrov",
    "Quill",
    "Sato",
    "Teague",
    "Voss",
];

const STREETS: &[&str] = &[
    "Elm", "Linden", "Copper", "Harbor", "Mill", "Orchard", "Lantern", "Willow", "Juniper", "Foundry", "Quarry", "Bell", "Thistle",
    "Cobble", "Saffron", "Rook", "Heron", "Amber",
];
const AVENUES: &[&str] = &[
    "Market",
    "Kingfisher",
    "Granite",
    "Meadow",
    "Beacon",
    "Larch",
    "Clover",
    "Signal",
    "Tallow",
    "Ivy",
    "Garnet",
    "Pewter",
    "Hazel",
    "Marigold",
];

const TOWN_A: &[&str] = &[
    "Ash", "Briar", "Copper", "Elder", "Fern", "Glen", "Hollow", "Lark", "Mill", "Oak", "Raven", "Stone", "Thorn", "Willow", "Amber",
    "Kestrel",
];
const TOWN_B: &[&str] = &["ford", "haven", "brook", "field", "mere", "stead", "wick", "vale", "bridge", "combe"];

fn biz_names(kind: BizKind) -> &'static [&'static str] {
    match kind {
        BizKind::Grocery => &["Green Basket", "Daily Harvest", "Corner Larder", "Market Hall Grocers", "The Pantry Co."],
        BizKind::Cafe => {
            &["The Copper Kettle", "Morning Fern", "Little Ember", "Bluebird Café", "Steam & Sparrow", "The Quiet Cup", "Paper Moon Café"]
        }
        BizKind::Restaurant => &["The Lantern Table", "Olive & Ash", "Saltgrass Kitchen", "The Long Supper", "Ember & Thyme"],
        BizKind::Bar => &["The Crooked Anchor", "The Night Owl", "Hollow Oak Tavern", "The Last Lamp", "Fox & Fiddle"],
        BizKind::Bakery => &["Golden Crust", "Rise & Shine", "Flour Moon Bakery", "The Warm Loaf"],
        BizKind::Bookstore => &["Dog-Eared Books", "The Margin", "Inkwell Books", "Lamplight Pages"],
        BizKind::Office => &[
            "Northlight Analytics",
            "Meridian Data Co.",
            "Bluepine Consulting",
            "Halcyon Systems",
            "Parallax Partners",
            "Brightwater Ledger",
        ],
        BizKind::Workshop => &["Ironwood Works", "Tinker & Gear", "Cedar Joinery", "Kilnfire Ceramics", "Brass Hollow Fabrication"],
        BizKind::TownHall => &["Town Hall"],
        BizKind::Park => &["Commons Park", "Willow Green", "Lantern Gardens", "Heron Park"],
        BizKind::School => &["Town School"],
    }
}

pub fn town_name(seed: u64) -> String {
    let mut r = Rng::derive(seed, 77);
    format!("{}{}", r.pick(TOWN_A), r.pick(TOWN_B))
}

struct Planned {
    sizes: Vec<(u8, u8)>, // household: (adults kind, size) - kind: 0 single,1 couple,2 family,3 roommates
}

fn plan_households(pop: u32, rng: &mut Rng) -> Planned {
    let mut sizes = Vec::new();
    let mut total = 0u32;
    while total < pop {
        let r = rng.f32();
        let (kind, size) = if r < 0.34 {
            (0u8, 1u8)
        } else if r < 0.64 {
            (1, 2)
        } else if r < 0.80 {
            (2, 3 + rng.usize(2) as u8)
        } else {
            (3, 2 + rng.usize(2) as u8)
        };
        let size = size.min((pop - total) as u8).max(1);
        let kind = if size == 1 { 0 } else { kind };
        total += size as u32;
        sizes.push((kind, size));
    }
    Planned { sizes }
}

pub fn random_personality(rng: &mut Rng, shift: f32) -> Personality {
    let mut t = || (0.5 + rng.normalish() * 0.2).clamp(0.02, 0.98);
    let mut p = Personality {
        openness: t(),
        conscientiousness: t(),
        extraversion: t(),
        agreeableness: t(),
        stability: t(),
        risk: t(),
        ambition: t(),
        sociability: t(),
    };
    if shift != 0.0 {
        p.extraversion = (p.extraversion + shift).clamp(0.02, 0.98);
        p.sociability = (p.sociability + shift).clamp(0.02, 0.98);
        p.agreeableness = (p.agreeableness + shift * 0.5).clamp(0.02, 0.98);
    }
    p
}

/// Personal values, loosely correlated with personality (ambitious people value status, etc.).
pub fn random_values(rng: &mut Rng, p: &Personality) -> Values {
    let mut n = |base: f32| (base + rng.normalish() * 0.15).clamp(0.02, 0.98);
    Values {
        family: n(0.35 + p.agreeableness * 0.3),
        wealth: n(0.25 + p.ambition * 0.4),
        status: n(0.15 + p.ambition * 0.35 + p.extraversion * 0.15),
        community: n(0.2 + p.sociability * 0.35 + p.agreeableness * 0.15),
        security: n(0.6 - p.risk * 0.4 + (1.0 - p.stability) * 0.1),
        adventure: n(0.15 + p.openness * 0.35 + p.risk * 0.2),
    }
}

pub fn random_interests(rng: &mut Rng) -> Vec<Interest> {
    let mut all = Interest::ALL.to_vec();
    rng.shuffle(&mut all);
    all.truncate(1 + rng.usize(2));
    all.sort();
    all
}

pub fn random_appearance(rng: &mut Rng, age: u32) -> Appearance {
    Appearance {
        skin: rng.usize(6) as u8,
        hair: if age > 62 { 6 + rng.usize(2) as u8 } else { rng.usize(6) as u8 },
        hair_style: rng.usize(5) as u8,
        top: rng.usize(12) as u8,
        bottom: rng.usize(6) as u8,
        accessory: if rng.chance(0.3) { 1 + rng.usize(3) as u8 } else { 0 },
    }
}

fn job_counts(pop: u32) -> Vec<(BizKind, u32)> {
    let p = pop as f32;
    let n = |div: f32, min: u32| ((p / div).round() as u32).max(min);
    vec![
        (BizKind::Grocery, n(55.0, 1)),
        (BizKind::Cafe, n(40.0, 1)),
        (BizKind::Restaurant, n(70.0, 1)),
        (BizKind::Bar, n(80.0, 1)),
        (BizKind::Bakery, n(90.0, 1)),
        (BizKind::Bookstore, n(140.0, 1)),
        (BizKind::Workshop, n(55.0, 1)),
    ]
}

pub fn new_citizen(
    world_tick: u64,
    id: CitizenId,
    rng: &mut Rng,
    first: String,
    last: String,
    age: u32,
    household: HouseholdId,
    shift: f32,
) -> Citizen {
    let personality = random_personality(rng, shift);
    let appearance = random_appearance(rng, age);
    let skill = (0.35 + rng.f32() * 0.4 + (age.min(50) as f32 - 18.0) * 0.006).clamp(0.1, 1.0);
    let values = random_values(rng, &personality);
    let interests = random_interests(rng);
    let vocation = *rng.pick(&BizKind::ALL_PRIVATE);
    Citizen {
        id,
        first_name: first,
        last_name: last,
        age,
        birthday: rng.usize(crate::time::DAYS_PER_YEAR as usize) as u32,
        status: LifeStatus::Active,
        arrived_day: world_tick / TICKS_PER_DAY,
        personality,
        appearance,
        household,
        job: None,
        vocation,
        skill,
        money: 0,
        needs: Needs {
            food: 60.0 + rng.f32() * 30.0,
            energy: 88.0 + rng.f32() * 12.0,
            social: 40.0 + rng.f32() * 50.0,
            fun: 40.0 + rng.f32() * 50.0,
        },
        mood: 0.3,
        stress: 0.1,
        x: 0,
        y: 0,
        inside: None,
        activity: Activity {
            kind: ActionKind::Idle,
            target: None,
            partner: None,
            phase: Phase::Perform { until: world_tick },
            started: world_tick,
            commitment: None,
            duration: 0,
        },
        goals: Vec::new(),
        commitments: Vec::new(),
        memories: Vec::new(),
        relations: BTreeMap::new(),
        reputation: 0.5,
        venue_pref: BTreeMap::new(),
        decisions: VecDeque::new(),
        timeline: VecDeque::new(),
        job_satisfaction: 0.6,
        days_unemployed: 0,
        days_broke: 0,
        last_talk: 0,
        retired: age >= crate::economy::RETIREMENT_AGE,
        restlessness: 0.0,
        decision_count: 0,
        path_failures: 0,
        last_job_search: 0,
        unreachable: Vec::new(),
        values,
        interests,
        ambitions: Vec::new(),
        beliefs: Vec::new(),
        parents: Vec::new(),
        children: Vec::new(),
        born_day: None,
        died_day: None,
        education: Education { school_days: 0, level: if age >= 18 { 2 } else { 1 }, graduated_day: None },
        job_history: Vec::new(),
        home_history: Vec::new(),
        clubs: Vec::new(),
        peak_money: 0,
    }
}

/// Place a building of size (w,h) inside a 4x4 lot, touching the road it faces.
fn place_in_lot(lot: &Lot, w: i32, h: i32, jitter: i32) -> (i32, i32, (i32, i32), (i32, i32)) {
    let (x, y) = match lot.facing {
        Facing::North => (lot.x + ((lot.w - w) / 2 + jitter).clamp(0, lot.w - w), lot.y),
        Facing::South => (lot.x + ((lot.w - w) / 2 + jitter).clamp(0, lot.w - w), lot.y + lot.h - h),
        Facing::West => (lot.x, lot.y + ((lot.h - h) / 2 + jitter).clamp(0, lot.h - h)),
        Facing::East => (lot.x + lot.w - w, lot.y + ((lot.h - h) / 2 + jitter).clamp(0, lot.h - h)),
    };
    let door = match lot.facing {
        Facing::North => (x + w / 2, y),
        Facing::South => (x + w / 2, y + h - 1),
        Facing::West => (x, y + h / 2),
        Facing::East => (x + w - 1, y + h / 2),
    };
    let (dx, dy) = crate::map::facing_delta(lot.facing);
    (x, y, door, (door.0 + dx, door.1 + dy))
}

fn kind_size(kind: BuildingKind, rng: &mut Rng) -> (i32, i32, u8) {
    match kind {
        BuildingKind::House => {
            if rng.chance(0.5) {
                (2, 2, 1 + rng.usize(2) as u8)
            } else {
                (3, 2, 1 + rng.usize(2) as u8)
            }
        }
        BuildingKind::Apartment => (3, 3, 3 + rng.usize(3) as u8),
        BuildingKind::Office => (3, 3, 4 + rng.usize(3) as u8),
        BuildingKind::Workshop => (3, 3, 1 + rng.usize(2) as u8),
        BuildingKind::Grocery | BuildingKind::Restaurant => (3, 2, 1 + rng.usize(2) as u8),
        BuildingKind::School => (3, 3, 2),
        _ => (2, 2, 1 + rng.usize(2) as u8),
    }
}

pub struct Address {
    pub street: String,
}

fn street_for(lot: &Lot, map: &TileMap) -> String {
    let _ = map;
    match lot.facing {
        Facing::North => STREETS[(lot.block.1 as usize) % STREETS.len()].to_string() + " Street",
        Facing::South => STREETS[((lot.block.1 + 1) as usize) % STREETS.len()].to_string() + " Street",
        Facing::West => AVENUES[(lot.block.0 as usize) % AVENUES.len()].to_string() + " Avenue",
        Facing::East => AVENUES[((lot.block.0 + 1) as usize) % AVENUES.len()].to_string() + " Avenue",
    }
}

pub fn generate(seed: u64, config: WorldConfig) -> World {
    let mut rng = Rng::new(seed);
    let pop = config.population.clamp(4, 2000);
    let plan = plan_households(pop, &mut rng);
    let households_n = plan.sizes.len() as u32;

    // Residential lots: mix of houses (1 unit) and apartment blocks (4-6 units).
    let mut residential: Vec<(BuildingKind, u32)> = Vec::new();
    let mut units = 0u32;
    let target_units = (households_n as f32 * 1.15).ceil() as u32 + 1;
    while units < target_units {
        if rng.chance(0.55) || target_units - units <= 2 {
            residential.push((BuildingKind::House, 1));
            units += 1;
        } else {
            let u = 4 + rng.usize(3) as u32;
            residential.push((BuildingKind::Apartment, u));
            units += u;
        }
    }

    // Commercial: retail + workshops + enough offices for ~90% employment.
    let mut commercial: Vec<BizKind> = Vec::new();
    for (k, n) in job_counts(pop) {
        for _ in 0..n {
            commercial.push(k);
        }
    }
    // Families with children need a school.
    if pop >= 30 {
        commercial.push(BizKind::School);
    }
    let adults_working = (pop as f32 * 0.82) as u32;
    let parks = (pop / 170).max(1);
    let mut jobs: u32 =
        commercial.iter().map(|k| k.base_staff()).sum::<u32>() + BizKind::TownHall.base_staff() + parks * BizKind::Park.base_staff();
    while jobs < (adults_working as f32 * 0.9) as u32 {
        commercial.push(BizKind::Office);
        jobs += BizKind::Office.base_staff();
    }
    let vacant = ((commercial.len() as f32 * 0.15).ceil() as u32).max(2);
    let lots_needed = residential.len() as u32 + commercial.len() as u32 + vacant;
    let blocks = 1 + parks + ((lots_needed as f32 / 4.0) * 1.18).ceil() as u32;
    let bx = ((blocks as f32 * 1.35).sqrt().ceil() as i32).max(2);
    let by = ((blocks as f32 / bx as f32).ceil() as i32).max(2);

    let (mut map, lots) = TileMap::generate_grid(bx, by, &mut rng);
    let mut world = World {
        schema: SCHEMA_VERSION,
        town: town_name(seed),
        seed,
        tick: START_TICK,
        rng: Rng::derive(seed, 1),
        config: WorldConfig { population: pop, ..config },
        map: TileMap::new(1, 1),
        buildings: Vec::new(),
        citizens: Vec::new(),
        households: Vec::new(),
        businesses: Vec::new(),
        treasury: 0,
        external: 0,
        money_supply: 0,
        weather: Weather { kind: WeatherKind::Clear, temperature: 14.0, since_tick: START_TICK, intensity: 0.0 },
        next_event_id: 1,
        recent_events: VecDeque::new(),
        chronicle: VecDeque::new(),
        stats: VecDeque::new(),
        interventions: VecDeque::new(),
        talk_feed: VecDeque::new(),
        next_commitment_id: 1,
        climate: 1.0,
        milestones: BTreeSet::new(),
        interactions_today: 0,
        gatherings_today: BTreeSet::new(),
        outbox: Vec::new(),
        occupancy: Vec::new(),
        decide_depth: 0,
        clubs: Vec::new(),
        constructions: Vec::new(),
        spread_log: VecDeque::new(),
        rumours: VecDeque::new(),
        housing_pressure_days: 0,
        labour_surplus_days: 0,
    };

    // ---- zoning by block
    let mut block_ids: Vec<(i32, i32, f32)> = Vec::new();
    for j in 0..by {
        for i in 0..bx {
            let c = lots.iter().find(|l| l.block == (i, j)).map(|l| l.centrality).unwrap_or(0.0);
            block_ids.push((i, j, c));
        }
    }
    block_ids.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap().then((a.1, a.0).cmp(&(b.1, b.0))));
    let civic_block = (block_ids[0].0, block_ids[0].1);
    // Parks: spread across mid-distance blocks.
    let mut park_blocks = Vec::new();
    let mid = block_ids.len() / 2;
    for k in 0..parks as usize {
        let idx = (mid + k * 3).min(block_ids.len() - 1);
        let b = (block_ids[idx].0, block_ids[idx].1);
        if b != civic_block && !park_blocks.contains(&b) {
            park_blocks.push(b);
        }
    }
    if park_blocks.is_empty() {
        park_blocks.push((block_ids[1].0, block_ids[1].1));
    }

    // ---- civic block: plaza + town hall
    let (ci, cj) = civic_block;
    let (ox, oy) = (ci * PITCH + 1, cj * PITCH + 1);
    for y in oy..oy + BLOCK {
        for x in ox..ox + BLOCK {
            map.tiles[(y * map.width + x) as usize] = Tile::Plaza;
        }
    }
    let th = world_add_building(
        &mut world,
        &mut map,
        BuildingKind::TownHall,
        "Town Hall".into(),
        (ox + 2, oy + 1, 4, 3),
        4,
        Facing::South,
        (ox + 4, oy + 3),
        (ox + 4, oy + 4),
        &mut rng,
    );
    map.decor.push(DecorItem { x: ox + 4, y: oy + 6, kind: Decor::Fountain });
    for (dx, dy) in [(0, 0), (7, 0), (0, 7), (7, 7)] {
        map.decor.push(DecorItem { x: ox + dx, y: oy + dy, kind: Decor::TreeRound });
    }
    for (dx, dy) in [(1, 5), (6, 5), (2, 7), (5, 7)] {
        map.decor.push(DecorItem { x: ox + dx, y: oy + dy, kind: Decor::Bench });
    }
    let _ = th;

    // ---- parks
    let mut park_buildings = Vec::new();
    for (pi, &(i, j)) in park_blocks.iter().enumerate() {
        let (ox, oy) = (i * PITCH + 1, j * PITCH + 1);
        for y in oy..oy + BLOCK {
            for x in ox..ox + BLOCK {
                map.tiles[(y * map.width + x) as usize] = Tile::Park;
            }
        }
        // Pond
        for (dx, dy) in [(4, 4), (5, 4), (4, 5), (5, 5), (5, 3)] {
            map.tiles[((oy + dy) * map.width + ox + dx) as usize] = Tile::Water;
        }
        let name = biz_names(BizKind::Park)[pi % biz_names(BizKind::Park).len()].to_string();
        let bid = world.buildings.len() as u32;
        world.buildings.push(Building {
            id: bid,
            kind: BuildingKind::Park,
            street: name.clone(),
            name,
            x: ox,
            y: oy,
            w: BLOCK,
            h: BLOCK,
            floors: 0,
            facing: Facing::West,
            door: (ox, oy + 3),
            access: (ox - 1, oy + 3),
            style: rng.next_u32(),
            units: 0,
            rent: 0,
            households: vec![],
            business: None,
            capacity: 60,
            blocked: false,
        });
        park_buildings.push(bid);
        for y in oy..oy + BLOCK {
            for x in ox..ox + BLOCK {
                if map.get(x, y) != Tile::Park {
                    continue;
                }
                let n = rng.f32();
                let edge = x == ox || y == oy || x == ox + BLOCK - 1 || y == oy + BLOCK - 1;
                if edge && n < 0.35 {
                    let kind = *rng.pick(&[Decor::TreeRound, Decor::TreeBlossom, Decor::TreePine]);
                    map.decor.push(DecorItem { x, y, kind });
                } else if !edge && n < 0.08 {
                    map.decor.push(DecorItem { x, y, kind: Decor::Flowers });
                } else if !edge && n < 0.12 {
                    map.decor.push(DecorItem { x, y, kind: Decor::Bench });
                }
            }
        }
    }

    // ---- remaining lots
    let mut free_lots: Vec<Lot> = lots.into_iter().filter(|l| l.block != civic_block && !park_blocks.contains(&l.block)).collect();
    free_lots.sort_by(|a, b| {
        a.centrality.partial_cmp(&b.centrality).unwrap().then((a.block.1, a.block.0, a.y, a.x).cmp(&(b.block.1, b.block.0, b.y, b.x)))
    });
    let n_comm = commercial.len() + vacant as usize;
    // Commercial lots are the most central ones; shuffle kinds so districts mix.
    rng.shuffle(&mut commercial);
    let mut comm_kinds: Vec<Option<BizKind>> = commercial.into_iter().map(Some).collect();
    for _ in 0..vacant {
        comm_kinds.push(None);
    }
    rng.shuffle(&mut comm_kinds);
    let comm_lots: Vec<Lot> = free_lots.iter().take(n_comm).cloned().collect();
    let rest: Vec<Lot> = free_lots.iter().skip(n_comm).cloned().collect();

    let mut businesses_planned: Vec<(BizKind, BuildingId)> = Vec::new();
    for (lot, kind) in comm_lots.iter().zip(comm_kinds.iter()) {
        let bkind = kind.map(|k| k.building_kind()).unwrap_or(BuildingKind::Vacant);
        let (w, h, floors) = kind_size(bkind, &mut rng);
        let jitter = rng.range(-1, 2) as i32;
        let (x, y, door, access) = place_in_lot(lot, w, h, jitter);
        let name = street_for(lot, &map);
        let bid = world_add_building(&mut world, &mut map, bkind, name, (x, y, w, h), floors, lot.facing, door, access, &mut rng);
        if let Some(k) = kind {
            businesses_planned.push((*k, bid));
        }
        decorate_lot(&mut map, lot, &mut rng, 0.25);
    }

    // Residential: spread over remaining lots; leave some as gardens.
    let mut res_lots = rest.clone();
    rng.shuffle(&mut res_lots);
    let mut res_iter = res_lots.into_iter();
    let mut residential_ids = Vec::new();
    for (kind, units) in residential.iter() {
        let Some(lot) = res_iter.next() else { break };
        let (w, h, floors) = kind_size(*kind, &mut rng);
        let jitter = rng.range(-1, 2) as i32;
        let (x, y, door, access) = place_in_lot(&lot, w, h, jitter);
        let street = street_for(&lot, &map);
        let number = 1 + (hash3(seed, x as u64, y as u64) % 98) as u32;
        let name = format!("{} {}", number, street);
        let bid = world_add_building(&mut world, &mut map, *kind, name, (x, y, w, h), floors, lot.facing, door, access, &mut rng);
        let b = &mut world.buildings[bid as usize];
        b.units = *units;
        b.rent = if *kind == BuildingKind::House { 4_200 } else { 2_900 } + rng.range(-400, 600);
        residential_ids.push(bid);
        decorate_lot(&mut map, &lot, &mut rng, 0.45);
    }
    for lot in res_iter {
        decorate_lot(&mut map, &lot, &mut rng, 0.6);
    }
    // Street lamps at block corners.
    for j in 0..by {
        for i in 0..bx {
            let (ox, oy) = (i * PITCH + 1, j * PITCH + 1);
            for (dx, dy) in [(0, 0), (BLOCK - 1, BLOCK - 1)] {
                let (x, y) = (ox + dx, oy + dy);
                if map.get(x, y) == Tile::Grass && !map.decor.iter().any(|d| d.x == x && d.y == y) {
                    map.decor.push(DecorItem { x, y, kind: Decor::Lamp });
                }
            }
        }
    }
    map.decor.sort_by_key(|d| (d.y, d.x));
    map.decor.dedup_by_key(|d| (d.x, d.y));
    world.map = map;

    // ---- money system
    let scale = pop as i64;
    world.external = 5_000_000_000; // the outside economy: effectively unbounded but finite
    world.treasury = 150_000 * scale + 2_000_000;

    // ---- households & citizens
    let mut unit_slots: Vec<BuildingId> = Vec::new();
    for &bid in &residential_ids {
        for _ in 0..world.buildings[bid as usize].units {
            unit_slots.push(bid);
        }
    }
    rng.shuffle(&mut unit_slots);
    let mut used_first: BTreeSet<String> = BTreeSet::new();
    let mut next_first = |rng: &mut Rng| -> String {
        for _ in 0..20 {
            let n = rng.pick(FIRST_NAMES).to_string();
            if !used_first.contains(&n) {
                used_first.insert(n.clone());
                return n;
            }
        }
        rng.pick(FIRST_NAMES).to_string()
    };
    for (hi, (kind, size)) in plan.sizes.iter().enumerate() {
        let hid = hi as u32;
        let last = rng.pick(LAST_NAMES).to_string();
        let home = unit_slots.pop();
        let mut members = Vec::new();
        // Families: two parents and their children (some grown up, many still at home and school).
        let grown = *kind == 2 && rng.chance(0.35);
        let parent_age = if grown { 44 + rng.usize(20) as u32 } else { 28 + rng.usize(20) as u32 };
        for m in 0..*size {
            let age = match (kind, m) {
                (2, 0) | (2, 1) => parent_age + rng.usize(4) as u32,
                (2, _) if grown => 18 + rng.usize(8) as u32,
                (2, _) => (2 + rng.usize(16) as u32).min(parent_age.saturating_sub(20)),
                (3, _) => 20 + rng.usize(15) as u32,
                _ => 19 + rng.usize(60) as u32,
            };
            let last_name = if *kind == 3 { rng.pick(LAST_NAMES).to_string() } else { last.clone() };
            let first = next_first(&mut rng);
            let id = world.citizens.len() as u32;
            let mut c = new_citizen(world.tick, id, &mut rng, first, last_name, age, hid, 0.0);
            c.money = if age < 18 { 0 } else { (20_000 + (rng.f32() * rng.f32() * 600_000.0) as i64) + age as i64 * 800 };
            if age < 18 {
                c.skill = 0.1;
                c.education.school_days = (age.saturating_sub(6) * 150).min(1_800);
            }
            if *kind == 2 && m >= 2 && members.len() >= 2 {
                c.parents = vec![members[0], members[1]];
            }
            members.push(id);
            world.citizens.push(c);
        }
        // Relations inside household
        for a in 0..members.len() {
            for b in 0..members.len() {
                if a == b {
                    continue;
                }
                let (ia, ib) = (members[a], members[b]);
                let mut r = Relation::new(world.tick);
                match kind {
                    1 => {
                        r.bond = Bond::Partner;
                        r.familiarity = 0.9;
                        r.affinity = 0.55 + rng.f32() * 0.35;
                        r.trust = 0.8;
                        r.romance = 0.75;
                    }
                    2 => {
                        if a < 2 && b < 2 {
                            r.bond = Bond::Partner;
                            r.romance = 0.6;
                        } else {
                            r.bond = Bond::Family;
                        }
                        r.familiarity = 0.95;
                        r.affinity = 0.4 + rng.f32() * 0.4;
                        r.trust = 0.75;
                    }
                    _ => {
                        r.familiarity = 0.6;
                        r.affinity = 0.3 + rng.f32() * 0.3;
                        r.trust = 0.55;
                    }
                }
                world.citizens[ia as usize].relations.insert(ib, r);
            }
        }
        if *kind == 2 {
            for &child in members.iter().skip(2) {
                for &parent in members.iter().take(2) {
                    world.citizens[parent as usize].children.push(child);
                }
            }
        }
        let name = if *kind == 3 { "Shared flat".to_string() } else { format!("The {}s", last) };
        world.households.push(Household {
            id: hid,
            name,
            members: members.clone(),
            home,
            pantry: 4 + rng.usize(6) as i32,
            arrears: 0,
            days_in_arrears: 0,
            formed_day: 0,
            owned: false,
        });
        if let Some(h) = home {
            world.buildings[h as usize].households.push(hid);
        }
    }
    // Siblings living apart: occasional family ties across households.
    let n = world.citizens.len();
    for _ in 0..(n / 12) {
        let a = rng.usize(n) as u32;
        let b = rng.usize(n) as u32;
        if a == b || world.citizens[a as usize].household == world.citizens[b as usize].household {
            continue;
        }
        if world.citizens[a as usize].relations.contains_key(&b) {
            continue;
        }
        let surname = world.citizens[a as usize].last_name.clone();
        world.citizens[b as usize].last_name = surname;
        for (x, y) in [(a, b), (b, a)] {
            let mut r = Relation::new(world.tick);
            r.bond = Bond::Family;
            r.familiarity = 0.85;
            r.affinity = 0.2 + rng.f32() * 0.6;
            r.trust = 0.7;
            world.citizens[x as usize].relations.insert(y, r);
        }
    }

    // ---- businesses
    let mut owner_pool: Vec<u32> =
        world.citizens.iter().filter(|c| !c.retired && c.age >= 25 && c.personality.ambition > 0.55).map(|c| c.id).collect();
    rng.shuffle(&mut owner_pool);
    world_add_business(&mut world, BizKind::TownHall, 0, None, &mut rng);
    for &pb in &park_buildings {
        world_add_business(&mut world, BizKind::Park, pb, None, &mut rng);
    }
    for (k, bid) in businesses_planned {
        let owner = if !k.exports() && !k.is_public() && rng.chance(0.6) { owner_pool.pop() } else { None };
        world_add_business(&mut world, k, bid, owner, &mut rng);
    }
    // Owners work at their own business.
    for bi in 0..world.businesses.len() {
        if let Some(o) = world.businesses[bi].owner {
            crate::economy::assign_job(&mut world, o, bi as u32, true);
        }
    }
    // Fill jobs from the workforce, preferring vocation matches.
    let mut workforce: Vec<u32> = world.citizens.iter().filter(|c| !c.retired && c.age >= 18 && c.job.is_none()).map(|c| c.id).collect();
    rng.shuffle(&mut workforce);
    let keep_unemployed = (workforce.len() as f32 * 0.06).ceil() as usize;
    let mut idle: Vec<u32> = workforce.split_off(workforce.len().saturating_sub(keep_unemployed));
    for bi in 0..world.businesses.len() {
        let kind = world.businesses[bi].kind;
        while (world.businesses[bi].employees.len() as u32) < world.businesses[bi].target_staff {
            let pos = workforce.iter().position(|&c| world.citizens[c as usize].vocation == kind).or(if workforce.is_empty() {
                None
            } else {
                Some(0)
            });
            let Some(p) = pos else { break };
            let cid = workforce.remove(p);
            crate::economy::assign_job(&mut world, cid, bi as u32, false);
        }
    }
    idle.extend(workforce);
    for c in idle {
        world.citizens[c as usize].days_unemployed = rng.usize(5) as u32;
    }

    // Coworkers know each other a little.
    for bi in 0..world.businesses.len() {
        let staff = world.businesses[bi].employees.clone();
        for &a in &staff {
            for &b in &staff {
                if a != b {
                    let r = world.citizens[a as usize].relations.entry(b).or_insert_with(|| Relation::new(START_TICK));
                    r.familiarity = r.familiarity.max(0.15 + rng.f32() * 0.15);
                    r.affinity = r.affinity.max(0.05 + rng.f32() * 0.1);
                }
            }
        }
    }

    // ---- initial placement: everyone asleep at home
    for i in 0..world.citizens.len() {
        let hid = world.citizens[i].household as usize;
        let home = world.households[hid].home;
        if let Some(h) = home {
            let door = world.buildings[h as usize].door;
            let c = &mut world.citizens[i];
            c.x = door.0;
            c.y = door.1;
            c.inside = Some(h);
            let wake = 6 * 60 + 15 + (rng.f32() * 75.0 * (1.0 - c.personality.conscientiousness)) as u64;
            c.activity = Activity {
                kind: ActionKind::Sleep,
                target: Some(h),
                partner: None,
                phase: Phase::Perform { until: wake },
                started: START_TICK,
                commitment: None,
                duration: 0,
            };
        }
        crate::daily::refresh_goals(&mut world, i as u32);
    }

    world.money_supply = world.total_money();
    world.rebuild_occupancy();
    let town = world.town.clone();
    let p = world.population();
    let nb = world.businesses.iter().filter(|b| !b.kind.is_public()).count();
    world.emit(
        EventKind::WorldFounded,
        90,
        vec![],
        Some(0),
        None,
        None,
        format!("{town} was founded with {p} residents and {nb} local businesses."),
    );
    world
}

#[allow(clippy::too_many_arguments)]
fn world_add_building(
    world: &mut World,
    map: &mut TileMap,
    kind: BuildingKind,
    name: String,
    rect: (i32, i32, i32, i32),
    floors: u8,
    facing: Facing,
    door: (i32, i32),
    access: (i32, i32),
    rng: &mut Rng,
) -> BuildingId {
    let (x, y, w, h) = rect;
    for yy in y..y + h {
        for xx in x..x + w {
            let i = (yy * map.width + xx) as usize;
            map.tiles[i] = Tile::Building;
        }
    }
    let id = world.buildings.len() as u32;
    let street = if kind == BuildingKind::TownHall {
        "the Town Square".to_string()
    } else {
        name.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ').to_string()
    };
    world.buildings.push(Building {
        id,
        kind,
        street,
        name,
        x,
        y,
        w,
        h,
        floors,
        facing,
        door,
        access,
        style: rng.next_u32(),
        units: 0,
        rent: 0,
        households: vec![],
        business: None,
        capacity: (w * h * floors.max(1) as i32 * 3) as u32,
        blocked: false,
    });
    id
}

fn decorate_lot(map: &mut TileMap, lot: &Lot, rng: &mut Rng, density: f32) {
    for y in lot.y..lot.y + lot.h {
        for x in lot.x..lot.x + lot.w {
            if map.get(x, y) != Tile::Grass {
                continue;
            }
            if rng.f32() < density {
                let kind = match rng.usize(10) {
                    0..=3 => Decor::TreeRound,
                    4 => Decor::TreePine,
                    5 => Decor::TreeBlossom,
                    6 | 7 => Decor::Bush,
                    _ => Decor::Flowers,
                };
                map.decor.push(DecorItem { x, y, kind });
            }
        }
    }
}

pub fn unique_business_name(world: &World, kind: BizKind, owner: Option<CitizenId>, rng: &mut Rng) -> String {
    let names = biz_names(kind);
    let taken: BTreeSet<&str> = world.businesses.iter().map(|b| b.name.as_str()).collect();
    if let Some(o) = owner {
        if rng.chance(0.35) && !matches!(kind, BizKind::TownHall | BizKind::Park) {
            let ln = &world.citizens[o as usize].last_name;
            let n = match kind {
                BizKind::Office => format!("{ln} & Partners"),
                BizKind::Workshop => format!("{ln} Joinery"),
                _ => format!("{ln}'s {}", kind.label()),
            };
            if !taken.contains(n.as_str()) {
                return n;
            }
        }
    }
    let start = rng.usize(names.len());
    for k in 0..names.len() {
        let n = names[(start + k) % names.len()];
        if !taken.contains(n) {
            return n.to_string();
        }
    }
    let base = names[start];
    for i in 2..1000 {
        let n = format!("{base} No. {i}");
        if !taken.contains(n.as_str()) {
            return n;
        }
    }
    base.to_string()
}

pub fn world_add_business(world: &mut World, kind: BizKind, building: BuildingId, owner: Option<CitizenId>, rng: &mut Rng) -> BusinessId {
    let id = world.businesses.len() as u32;
    let name = if kind == BizKind::TownHall {
        "Town Hall".to_string()
    } else if kind == BizKind::Park {
        world.buildings[building as usize].name.clone()
    } else {
        unique_business_name(world, kind, owner, rng)
    };
    let staff = if kind.is_public() {
        ((kind.base_staff() as f32) * world.config.public_spending).round().max(1.0) as u32
    } else {
        kind.base_staff()
    };
    let wage = (kind.base_wage() as f32 * world.config.wage_multiplier * (0.92 + rng.f32() * 0.16)) as i64;
    let cash = if kind.is_public() { 0 } else { wage * 8 * staff as i64 * 12 };
    // Business starting capital comes from the outside economy (investors/banks).
    world.external -= cash;
    world.businesses.push(Business {
        id,
        name: name.clone(),
        kind,
        building,
        owner,
        founded_day: world.tick / TICKS_PER_DAY,
        closed_day: None,
        status: BizStatus::Open,
        cash,
        stock: if kind.sells_meals() || kind.sells_groceries() || kind == BizKind::Bookstore { 40 } else { 0 },
        price: kind.base_price(),
        wage,
        employees: Vec::new(),
        target_staff: staff,
        applicants: Vec::new(),
        today: DayLedger::default(),
        history: VecDeque::new(),
        distress_days: 0,
        quality: 0.55 + rng.f32() * 0.3,
        hours_worked_today: 0.0,
    });
    let b = &mut world.buildings[building as usize];
    b.business = Some(id);
    if kind != BizKind::Park && kind != BizKind::TownHall {
        b.kind = kind.building_kind();
        b.name = name;
    }
    id
}
