use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::database::Database;
use crate::error::{CoreError, CoreResult};
use crate::workspace::{self, WorkspaceInfo};

pub struct Core {
    root: PathBuf,
    database: Mutex<Database>,
}

impl Core {
    pub fn open(root: impl AsRef<Path>) -> CoreResult<Self> {
        let root = root.as_ref().to_path_buf();
        let info = workspace::initialize(root.clone())
            .map_err(CoreError::InvalidInput)?;
        let database = Database::open(Path::new(&info.database_path))?;
        Ok(Self {
            root,
            database: Mutex::new(database),
        })
    }

    pub fn workspace_info(&self) -> CoreResult<WorkspaceInfo> {
        let mut info = workspace::get_info(self.root.clone());
        let database = self.database.lock().map_err(|_| CoreError::LockPoisoned)?;
        info.database_path = workspace::database_path(&self.root).to_string_lossy().into_owned();
        info.schema_version = database.schema_version()?;
        Ok(info)
    }

    pub fn integrity_check(&self) -> CoreResult<String> {
        self.database
            .lock()
            .map_err(|_| CoreError::LockPoisoned)?
            .integrity_check()
    }
}
