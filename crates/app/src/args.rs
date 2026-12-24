use std::{ffi::OsString, path::PathBuf};

pub const USAGE: &str = "\
Usage: twinframe-studio [options]

  --plugin FILE       Load an OBS plugin binary
  --plugin-data DIR   Folder with the plugin's data files (default: next to FILE)
  --safe-mode         Load none of the installed plugins
  --settings-folder DIR
                      Keep scenes and settings in this folder
  --smoke-test MS     Add a scene, close after MS milliseconds and fail if the
                      plugin added no dock
  --record            Record both layouts from the start, into the folder
                      `recordings` in the settings folder
  --platform-server URL
                      Use a stand-in on this computer for the streaming platforms";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    pub plugin: Option<Plugin>,
    pub safe_mode: bool,
    pub settings_folder: Option<PathBuf>,
    pub smoke_test_ms: Option<u16>,
    pub record: bool,
    pub platform_server: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Plugin {
    pub binary: PathBuf,
    pub data: PathBuf,
}

impl Args {
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Self, String> {
        let mut args = args.into_iter();
        let mut binary = None::<PathBuf>;
        let mut data = None::<PathBuf>;
        let mut safe_mode = false;
        let mut settings_folder = None;
        let mut smoke_test_ms = None;
        let mut record = false;
        let mut platform_server = None;
        while let Some(arg) = args.next() {
            let mut value = || {
                args.next()
                    .ok_or_else(|| format!("{} needs a value", arg.display()))
            };
            match arg.to_str() {
                Some("--plugin") => binary = Some(value()?.into()),
                Some("--plugin-data") => data = Some(value()?.into()),
                Some("--safe-mode") => safe_mode = true,
                Some("--record") => record = true,
                Some("--settings-folder") => settings_folder = Some(value()?.into()),
                Some("--platform-server") => platform_server = value()?.into_string().ok(),
                Some("--smoke-test") => {
                    let ms = value()?;
                    let ms = ms.to_str().and_then(|ms| ms.parse().ok());
                    smoke_test_ms = Some(ms.ok_or("--smoke-test needs a number up to 65535")?);
                }
                _ => return Err(format!("unknown option {}", arg.display())),
            }
        }
        let plugin = match (binary, data) {
            (Some(binary), data) => Some(Plugin {
                data: data.unwrap_or_else(|| binary.with_file_name("data")),
                binary,
            }),
            (None, Some(_)) => return Err("--plugin-data needs --plugin".into()),
            (None, None) => None,
        };
        Ok(Self {
            plugin,
            safe_mode,
            settings_folder,
            smoke_test_ms,
            record,
            platform_server,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Args, String> {
        Args::parse(args.iter().map(OsString::from))
    }

    #[test]
    fn reads_options() {
        assert_eq!(parse(&[]), Ok(Args::default()));
        assert_eq!(
            parse(&[
                "--plugin",
                "a/b.so",
                "--safe-mode",
                "--smoke-test",
                "500",
                "--record"
            ]),
            Ok(Args {
                plugin: Some(Plugin {
                    binary: "a/b.so".into(),
                    data: "a/data".into(),
                }),
                safe_mode: true,
                settings_folder: None,
                smoke_test_ms: Some(500),
                record: true,
                platform_server: None,
            })
        );
    }

    #[test]
    fn rejects_mistakes() {
        assert!(parse(&["--plugin"]).is_err());
        assert!(parse(&["--plugin-data", "x"]).is_err());
        assert!(parse(&["--smoke-test", "soon"]).is_err());
        assert!(parse(&["--other"]).is_err());
    }
}
