//! Native Godot user-data I/O. Only the inactive generation is ever replaced.
use crate::world::{
    GameSession,
    save::{Checkpoint, VERSION},
};
use godot::{
    classes::{
        DirAccess, FileAccess, HashingContext, Os, file_access::ModeFlags,
        hashing_context::HashType,
    },
    prelude::*,
};

const LIMIT: u64 = 256 * 1024;
const HASH: usize = 32;
fn digest(data: &[u8]) -> Result<PackedByteArray, String> {
    let mut ctx = HashingContext::new_gd();
    if ctx.start(HashType::SHA256) != godot::global::Error::OK
        || ctx.update(&PackedByteArray::from(data)) != godot::global::Error::OK
    {
        return Err("无法生成存档校验值".into());
    }
    Ok(ctx.finish())
}
fn read(path: &str) -> Result<Checkpoint, String> {
    let mut f = FileAccess::open(path, ModeFlags::READ)
        .ok_or_else(|| format!("读取失败：{:?}", FileAccess::get_open_error()))?;
    let len = f.get_length();
    if len <= HASH as u64 || len > LIMIT {
        return Err("存档长度异常".into());
    }
    let data = f.get_buffer(len as i64);
    if data.len() != len as usize {
        return Err("存档读取不完整".into());
    }
    let (hash, bytes) = data.as_slice().split_at(HASH);
    if digest(bytes)?.as_slice() != hash {
        return Err("校验值不符".into());
    }
    Checkpoint::decode(bytes)
}
struct Loaded {
    generation: u64,
    slot: usize,
    volume: [u8; 2],
    session: GameSession,
}
pub struct Store {
    dir: String,
    generation: u64,
    active: Option<usize>,
}
impl Store {
    pub fn for_launch() -> Option<Self> {
        // Engine tests and release checks must never read or overwrite a player's game.
        #[cfg(feature = "test-harness")]
        {
            if let Ok(id) = std::env::var("SHANHAI_SAVE_TEST_ID")
                && !id.is_empty()
                && id.len() < 64
                && id.bytes().all(|b| b.is_ascii_alphanumeric())
            {
                return Some(Self::new(format!("user://save-tests/{id}")));
            }
            if Os::singleton()
                .get_cmdline_user_args()
                .as_slice()
                .iter()
                .any(|a| *a == "--tanggu")
            {
                return Some(Self::new("user://tanggu-preview".into()));
            }
        }
        if cfg!(feature = "test-harness")
            || godot::classes::DisplayServer::singleton().get_name() == "headless"
            || Os::singleton()
                .get_cmdline_args()
                .as_slice()
                .iter()
                .any(|a| *a == "--script" || *a == "-s")
        {
            return None;
        }
        Some(Self::new("user://saves".into()))
    }
    fn new(dir: String) -> Self {
        Self {
            dir,
            generation: 0,
            active: None,
        }
    }
    fn path(&self, slot: usize) -> String {
        format!("{}/tanggu-{slot}.sav", self.dir)
    }
    fn best(&self) -> Result<Option<Loaded>, String> {
        let mut best: Option<Loaded> = None;
        let mut damaged = false;
        for slot in 0..2 {
            let path = self.path(slot);
            if !FileAccess::file_exists(&path) {
                continue;
            }
            let data = match read(&path) {
                Ok(c) if c.version != VERSION => {
                    return Err("存档版本与游戏不一致，请使用对应版本。".into());
                }
                Ok(c) => c,
                Err(e) => {
                    godot_warn!("{path}: {e}");
                    damaged = true;
                    continue;
                }
            };
            let generation = data.generation;
            let volume = data.volume;
            match data.resume() {
                Ok(session) if best.as_ref().is_none_or(|b| generation > b.generation) => {
                    best = Some(Loaded {
                        generation,
                        slot,
                        volume,
                        session,
                    })
                }
                Ok(_) => {}
                Err(e) => {
                    godot_warn!("{path}: {e}");
                    damaged = true;
                }
            }
        }
        if damaged {
            let Some(b) = &mut best else {
                return Err("没有可读的汤谷存档，文件已保留。请备份后修复或移走这些文件。".into());
            };
            b.session.world.recovered();
        }
        Ok(best)
    }
    pub fn load(&mut self) -> Result<Option<(GameSession, [u8; 2])>, String> {
        let Some(b) = self.best()? else {
            return Ok(None);
        };
        self.active = Some(b.slot);
        self.generation = b.generation;
        godot_print!(
            "TANGGU_LOAD generation={} arrival={:?}",
            b.generation,
            b.session.world.arrival()
        );
        Ok(Some((b.session, b.volume)))
    }
    pub fn save(&mut self, session: &GameSession, volume: [u8; 2]) -> Result<(), String> {
        if self.best()?.map_or(0, |b| b.generation) != self.generation {
            return Err("存档已发生变化，请勿覆盖其他进程的进度".into());
        }
        let slot = if self.active == Some(0) { 1 } else { 0 };
        let dest = self.path(slot);
        let tmp = format!("{dest}.{}.tmp", Os::singleton().get_process_id());
        let data = Checkpoint::capture(session, volume, self.generation + 1)?.encode()?;
        let hash = digest(&data)?;
        if DirAccess::make_dir_recursive_absolute(&self.dir) != godot::global::Error::OK {
            return Err("无法创建存档目录".into());
        }
        let mut file = FileAccess::open(&tmp, ModeFlags::WRITE)
            .ok_or_else(|| format!("无法写入存档：{:?}", FileAccess::get_open_error()))?;
        if !file.store_buffer(&hash) || !file.store_buffer(&PackedByteArray::from(data.as_slice()))
        {
            return Err("写入失败，请检查可用空间".into());
        }
        file.flush();
        let error = file.get_error();
        file.close();
        if error != godot::global::Error::OK {
            return Err(format!("存档写入失败：{error:?}"));
        }
        let check = read(&tmp)?;
        if check.encode()? != data {
            return Err("回读与本次存档不符".into());
        }
        check.resume()?;
        let err = DirAccess::rename_absolute(&tmp, &dest);
        if err != godot::global::Error::OK {
            return Err(format!("存档替换失败：{err:?}"));
        }
        self.active = Some(slot);
        self.generation += 1;
        godot_print!("TANGGU_SAVE generation={} path={dest}", self.generation);
        Ok(())
    }
}
