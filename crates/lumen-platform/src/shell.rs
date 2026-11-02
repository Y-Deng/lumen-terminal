#[cfg(unix)]
pub(crate) use crate::unix::shell::command as shell_command;
#[cfg(windows)]
pub(crate) use crate::windows::shell::command as shell_command;
