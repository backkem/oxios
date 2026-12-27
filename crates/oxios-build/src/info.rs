//! An app's `Info.plist`, as far as an app's build has to understand it.

use std::collections::BTreeMap;

use oxios_plist::Value;

use crate::error::Error;

/// What an `Info.plist` says of an app, once it has what an app must have.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Info {
    /// The app's own name among all apps, `org.oxios.counter`.
    pub identifier: String,
    /// The program's file name in the app's folder.
    pub executable: String,
    /// The oldest iOS it is for, as it is written there.
    pub oldest: String,
    /// Everything there.
    pub all: BTreeMap<String, Value>,
}

/// The oldest iOS an app here can be for: the first whose windows tell of a change of light, text size and shape by the
/// calls that `oxios-uikit` makes.
const LEAST: [u32; 3] = [17, 0, 0];

impl Info {
    /// Reads the text of an `Info.plist`.
    ///
    /// # Errors
    /// It is no property list, or lacks what an iPhone wants to know of an app.
    pub fn read(text: &str) -> Result<Info, Error> {
        let Value::Dict(all) = oxios_plist::read(text).map_err(|e| Error::new(e.to_string()))?
        else {
            return Err(Error::new("it is no `<dict>`"));
        };
        let text = |key: &str| match all.get(key) {
            Some(Value::Text(text)) if !text.is_empty() => Ok(text.clone()),
            _ => Err(Error::new(format!("it has no text for `{key}`"))),
        };
        let identifier = text("CFBundleIdentifier")?;
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
        if !identifier.chars().all(plain) {
            let why = "is of letters, digits, `-` and `.`";
            return Err(Error::new(format!("`CFBundleIdentifier` {why}")));
        }
        if text("CFBundlePackageType")? != "APPL" {
            return Err(Error::new("`CFBundlePackageType` is `APPL` for an app"));
        }
        for key in [
            "CFBundleName",
            "CFBundleVersion",
            "CFBundleShortVersionString",
        ] {
            text(key)?;
        }
        for (key, without) in [
            ("UIApplicationSceneManifest", "gives an app no window"),
            ("UILaunchScreen", "gives an app a part of the screen alone"),
        ] {
            if !matches!(all.get(key), Some(Value::Dict(_))) {
                let why = format!("it has no `<dict>` for `{key}`: without it iOS {without}");
                return Err(Error::new(why));
            }
        }
        let info = Info {
            identifier,
            executable: text("CFBundleExecutable")?,
            oldest: text("MinimumOSVersion")?,
            all,
        };
        if info.executable.contains(['/', '\\']) || info.executable.starts_with('.') {
            return Err(Error::new("`CFBundleExecutable` is no file's name"));
        }
        let [major, minor, _] = LEAST;
        match version(&info.oldest) {
            Some(oldest) if oldest >= LEAST => Ok(info),
            _ => Err(Error::new(format!(
                "`MinimumOSVersion` is a version from {major}.{minor} on, as `{major}.{minor}`"
            ))),
        }
    }
}

/// The three numbers of `17.0` or `17.0.1`.
pub(crate) fn version(text: &str) -> Option<[u32; 3]> {
    let mut version = [0; 3];
    let parts: Vec<&str> = text.split('.').collect();
    if parts.len() > 3 {
        return None;
    }
    for (number, part) in version.iter_mut().zip(parts) {
        let digits = part.bytes().all(|b| b.is_ascii_digit());
        *number = part.parse().ok().filter(|_| digits)?;
    }
    Some(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- Words, <key> & all. -->\n<plist version=\"1.0\">\n<dict>\
        <key>CFBundleExecutable</key><string>counter</string>\
        <key>CFBundleIdentifier</key><string>org.oxios.counter</string>\
        <key>CFBundleName</key><string>One &amp; one</string>\
        <key>CFBundlePackageType</key><string>APPL</string>\
        <key>CFBundleShortVersionString</key><string>0.1.0</string>\
        <key>CFBundleVersion</key><string>1</string>\
        <key>MinimumOSVersion</key><string>17.0</string>\
        <key>UIDeviceFamily</key><array><integer>1</integer></array>\
        <key>UIApplicationSceneManifest</key><dict><key>More</key><false/></dict>\
        <key>UILaunchScreen</key><dict/>\
        </dict></plist>\n";

    #[test]
    fn an_app_is_read() {
        let info = Info::read(APP).unwrap();
        assert_eq!(info.identifier, "org.oxios.counter");
        assert_eq!(
            (info.executable.as_str(), info.oldest.as_str()),
            ("counter", "17.0")
        );
        assert_eq!(
            info.all["CFBundleName"],
            Value::Text("One & one".to_owned())
        );
        assert_eq!(
            info.all["UIDeviceFamily"],
            Value::List(vec![Value::Whole(1)])
        );
    }

    #[test]
    fn what_an_iphone_would_not_take_is_named() {
        for (from, to, why) in [
            (
                "<string>org.oxios.counter<",
                "<string>org oxios<",
                "CFBundleIdentifier",
            ),
            ("<string>APPL<", "<string>FMWK<", "CFBundlePackageType"),
            ("<string>17.0<", "<string>16.4<", "from 17.0 on"),
            ("<string>17.0<", "<string>+17<", "from 17.0 on"),
            ("<string>counter<", "<string>../counter<", "no file's name"),
            (
                "CFBundleVersion",
                "CFBundleVersions",
                "no text for `CFBundleVersion`",
            ),
            (
                "UILaunchScreen",
                "UILaunchScreens",
                "a part of the screen alone",
            ),
            ("UIApplicationSceneManifest", "Scenes", "no window"),
        ] {
            let told = Info::read(&APP.replacen(from, to, 1))
                .unwrap_err()
                .to_string();
            assert!(told.contains(why), "{told}");
        }
    }

    #[test]
    fn what_is_cut_off_is_refused() {
        // Whatever is cut off anywhere.
        for end in 0..APP.trim_end().len() {
            assert!(Info::read(&APP[..end]).is_err(), "{end}");
        }
    }
}
