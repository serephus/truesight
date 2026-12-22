use crate::model::{
    HeroRow, HeroStatCounts, HistoryPoint, MatchupCounts, ModelRecord, RatingRecord, SnapshotRecord,
};
use redb::{TypeName, Value};

impl Value for HeroRow {
    type SelfType<'a>
        = HeroRow
    where
        Self: 'a;
    type AsBytes<'a>
        = Vec<u8>
    where
        Self: 'a;

    fn fixed_width() -> Option<usize> {
        None
    }

    fn from_bytes<'a>(data: &'a [u8]) -> Self::SelfType<'a>
    where
        Self: 'a,
    {
        let mut decoder = Decoder::new(data);
        let row = HeroRow {
            hero_id: decoder.u16(),
            name: decoder.string(),
            localized_name: decoder.string(),
            icon: decoder.string(),
            primary_attr: decoder.string(),
            attack_type: decoder.string(),
            roles: decoder.strings(),
            updated_at: decoder.u32(),
        };
        decoder.finish();
        row
    }

    fn as_bytes<'a, 'b: 'a>(value: &'a Self::SelfType<'b>) -> Self::AsBytes<'a>
    where
        Self: 'b,
    {
        let mut encoder = Encoder::new();
        encoder.u16(value.hero_id);
        encoder.string(&value.name);
        encoder.string(&value.localized_name);
        encoder.string(&value.icon);
        encoder.string(&value.primary_attr);
        encoder.string(&value.attack_type);
        encoder.strings(&value.roles);
        encoder.u32(value.updated_at);
        encoder.finish()
    }

    fn type_name() -> TypeName {
        TypeName::new("truesight::HeroRow")
    }
}

impl Value for MatchupCounts {
    type SelfType<'a>
        = MatchupCounts
    where
        Self: 'a;
    type AsBytes<'a>
        = Vec<u8>
    where
        Self: 'a;

    fn fixed_width() -> Option<usize> {
        Some(32)
    }

    fn from_bytes<'a>(data: &'a [u8]) -> Self::SelfType<'a>
    where
        Self: 'a,
    {
        let mut decoder = Decoder::new(data);
        let counts = MatchupCounts {
            games: decoder.u64(),
            lo_wins: decoder.u64(),
            lo_radiant_games: decoder.u64(),
            lo_radiant_wins: decoder.u64(),
        };
        decoder.finish();
        counts
    }

    fn as_bytes<'a, 'b: 'a>(value: &'a Self::SelfType<'b>) -> Self::AsBytes<'a>
    where
        Self: 'b,
    {
        let mut encoder = Encoder::new();
        encoder.u64(value.games);
        encoder.u64(value.lo_wins);
        encoder.u64(value.lo_radiant_games);
        encoder.u64(value.lo_radiant_wins);
        encoder.finish()
    }

    fn type_name() -> TypeName {
        TypeName::new("truesight::MatchupCounts")
    }
}

impl Value for HeroStatCounts {
    type SelfType<'a>
        = HeroStatCounts
    where
        Self: 'a;
    type AsBytes<'a>
        = Vec<u8>
    where
        Self: 'a;

    fn fixed_width() -> Option<usize> {
        Some(16)
    }

    fn from_bytes<'a>(data: &'a [u8]) -> Self::SelfType<'a>
    where
        Self: 'a,
    {
        let mut decoder = Decoder::new(data);
        let counts = HeroStatCounts {
            games: decoder.u64(),
            wins: decoder.u64(),
        };
        decoder.finish();
        counts
    }

    fn as_bytes<'a, 'b: 'a>(value: &'a Self::SelfType<'b>) -> Self::AsBytes<'a>
    where
        Self: 'b,
    {
        let mut encoder = Encoder::new();
        encoder.u64(value.games);
        encoder.u64(value.wins);
        encoder.finish()
    }

    fn type_name() -> TypeName {
        TypeName::new("truesight::HeroStatCounts")
    }
}

impl Value for SnapshotRecord {
    type SelfType<'a>
        = SnapshotRecord
    where
        Self: 'a;
    type AsBytes<'a>
        = Vec<u8>
    where
        Self: 'a;

    fn fixed_width() -> Option<usize> {
        None
    }

    fn from_bytes<'a>(data: &'a [u8]) -> Self::SelfType<'a>
    where
        Self: 'a,
    {
        let mut decoder = Decoder::new(data);
        let model = decoder.model();
        let ratings = decoder.ratings();
        decoder.finish();
        SnapshotRecord { model, ratings }
    }

    fn as_bytes<'a, 'b: 'a>(value: &'a Self::SelfType<'b>) -> Self::AsBytes<'a>
    where
        Self: 'b,
    {
        let mut encoder = Encoder::new();
        encoder.model(&value.model);
        encoder.ratings(&value.ratings);
        encoder.finish()
    }

    fn type_name() -> TypeName {
        TypeName::new("truesight::SnapshotRecord")
    }
}

impl Value for HistoryPoint {
    type SelfType<'a>
        = HistoryPoint
    where
        Self: 'a;
    type AsBytes<'a>
        = Vec<u8>
    where
        Self: 'a;

    fn fixed_width() -> Option<usize> {
        Some(36)
    }

    fn from_bytes<'a>(data: &'a [u8]) -> Self::SelfType<'a>
    where
        Self: 'a,
    {
        let mut decoder = Decoder::new(data);
        let point = HistoryPoint {
            computed_at: decoder.u32(),
            rating: decoder.f64(),
            rating_se: decoder.f64(),
            games: decoder.u64(),
            wins: decoder.u64(),
        };
        decoder.finish();
        point
    }

    fn as_bytes<'a, 'b: 'a>(value: &'a Self::SelfType<'b>) -> Self::AsBytes<'a>
    where
        Self: 'b,
    {
        let mut encoder = Encoder::new();
        encoder.u32(value.computed_at);
        encoder.f64(value.rating);
        encoder.f64(value.rating_se);
        encoder.u64(value.games);
        encoder.u64(value.wins);
        encoder.finish()
    }

    fn type_name() -> TypeName {
        TypeName::new("truesight::HistoryPoint")
    }
}

struct Encoder {
    bytes: Vec<u8>,
}

impl Encoder {
    fn new() -> Self {
        Self { bytes: Vec::new() }
    }

    fn finish(self) -> Vec<u8> {
        self.bytes
    }

    fn bool(&mut self, value: bool) {
        self.bytes.push(u8::from(value));
    }

    fn u8(&mut self, value: u8) {
        self.bytes.push(value);
    }

    fn u16(&mut self, value: u16) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn u32(&mut self, value: u32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn u64(&mut self, value: u64) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn f64(&mut self, value: f64) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn string(&mut self, value: &str) {
        self.u32(value.len() as u32);
        self.bytes.extend_from_slice(value.as_bytes());
    }

    fn strings(&mut self, values: &[String]) {
        self.u32(values.len() as u32);
        for value in values {
            self.string(value);
        }
    }

    fn model(&mut self, model: &ModelRecord) {
        self.u32(model.computed_at);
        self.string(&model.period);
        self.string(&model.patch);
        self.u32(model.window_start);
        self.u32(model.window_end);
        self.u64(model.matches);
        self.u32(model.heroes);
        self.f64(model.radiant_advantage);
        self.u8(model.iterations);
        self.bool(model.converged);
        self.f64(model.log_likelihood);
        self.f64(model.lambda);
    }

    fn rating(&mut self, rating: &RatingRecord) {
        self.u16(rating.hero_id);
        self.f64(rating.rating);
        self.f64(rating.rating_se);
        self.u64(rating.games);
        self.u64(rating.wins);
        self.f64(rating.win_rate);
        self.u16(rating.rank);
    }

    fn ratings(&mut self, ratings: &[RatingRecord]) {
        self.u32(ratings.len() as u32);
        for rating in ratings {
            self.rating(rating);
        }
    }
}

struct Decoder<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Decoder<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn finish(&self) {
        assert_eq!(self.pos, self.bytes.len(), "trailing bytes in stored value");
    }

    fn take(&mut self, len: usize) -> &'a [u8] {
        let end = self
            .pos
            .checked_add(len)
            .expect("stored value length overflow");
        assert!(end <= self.bytes.len(), "truncated stored value");
        let slice = &self.bytes[self.pos..end];
        self.pos = end;
        slice
    }

    fn array<const N: usize>(&mut self) -> [u8; N] {
        let slice = self.take(N);
        let mut bytes = [0u8; N];
        bytes.copy_from_slice(slice);
        bytes
    }

    fn bool(&mut self) -> bool {
        match self.u8() {
            0 => false,
            1 => true,
            other => panic!("invalid stored bool {other}"),
        }
    }

    fn u8(&mut self) -> u8 {
        self.array::<1>()[0]
    }

    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.array())
    }

    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.array())
    }

    fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.array())
    }

    fn f64(&mut self) -> f64 {
        f64::from_le_bytes(self.array())
    }

    fn string(&mut self) -> String {
        let len = self.u32() as usize;
        String::from_utf8(self.take(len).to_vec()).expect("invalid UTF-8 in stored string")
    }

    fn strings(&mut self) -> Vec<String> {
        let len = self.u32() as usize;
        (0..len).map(|_| self.string()).collect()
    }

    fn model(&mut self) -> ModelRecord {
        ModelRecord {
            computed_at: self.u32(),
            period: self.string(),
            patch: self.string(),
            window_start: self.u32(),
            window_end: self.u32(),
            matches: self.u64(),
            heroes: self.u32(),
            radiant_advantage: self.f64(),
            iterations: self.u8(),
            converged: self.bool(),
            log_likelihood: self.f64(),
            lambda: self.f64(),
        }
    }

    fn rating(&mut self) -> RatingRecord {
        RatingRecord {
            hero_id: self.u16(),
            rating: self.f64(),
            rating_se: self.f64(),
            games: self.u64(),
            wins: self.u64(),
            win_rate: self.f64(),
            rank: self.u16(),
        }
    }

    fn ratings(&mut self) -> Vec<RatingRecord> {
        let len = self.u32() as usize;
        (0..len).map(|_| self.rating()).collect()
    }
}
