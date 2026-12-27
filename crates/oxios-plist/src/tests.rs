use super::*;

/// A list with one of each.
fn each() -> Value {
    Value::of([
        ("a & b", Value::from("<text> & \"more\"")),
        ("empty", Value::from("")),
        ("whole", Value::Whole(-7)),
        ("real", Value::Real("1000".to_owned())),
        ("yes", Value::Truth(true)),
        ("date", Value::Date("2026-12-26T10:00:00Z".to_owned())),
        ("data", Value::Data((0..=255).collect())),
        ("nothing", Value::Data(Vec::new())),
        (
            "list",
            Value::List(vec![Value::Whole(1), Value::List(Vec::new())]),
        ),
        ("dict", Value::of([("none", Value::of([]))])),
    ])
}

#[test]
fn what_is_written_is_read_back() {
    let text = write(&each());
    assert_eq!(read(&text), Ok(each()));
    // And whatever is cut off anywhere is no list.
    for end in 0..text.trim_end().len() {
        assert!(read(&text[..end]).is_err(), "{end}");
    }
}

#[test]
fn it_looks_as_others_write_it() {
    let list = Value::of([("get-task-allow", Value::Truth(false))]);
    let text = write(&list);
    let body = text.split_once("<plist version=\"1.0\">\n").unwrap().1;
    assert_eq!(
        body,
        "<dict>\n\t<key>get-task-allow</key>\n\t<false/>\n</dict>\n</plist>\n"
    );
}

#[test]
fn data_is_read_over_lines() {
    let data = |text: &str| read(&format!("<plist><data>{text}</data></plist>")).ok();
    let told = |text: &str| Some(Value::Data(text.into()));
    // The examples of RFC 4648, section 10.
    for (text, bytes) in [
        ("", ""),
        ("Zg==", "f"),
        ("Zm8=", "fo"),
        ("Zm9v", "foo"),
        ("Zm9vYg==", "foob"),
        ("Zm9vYmE=", "fooba"),
        ("\n\tZm9v\n\tYmFy\n", "foobar"),
    ] {
        assert_eq!(data(text), told(bytes), "{text}");
    }
    for text in ["Zg", "Zg=", "Zh==", "Z===", "Zm9v!A==", "=Zg=", "===="] {
        assert_eq!(data(text), None, "{text}");
    }
}

#[test]
fn what_is_no_property_list_is_refused() {
    let deep = format!("<plist>{}", "<array>".repeat(100));
    for text in [
        "",
        "bplist00",
        "<plist/>",
        "<plist><dict>",
        "<plist><dict><string>a</string></dict></plist>",
        "<plist><dict><key>a</key></dict></plist>",
        "<plist><dict><key>a</key><true/><key>a</key><true/></dict></plist>",
        "<plist><dict/><dict/></plist>",
        "<plist><dict/></plist> more",
        "<plist><string>&#65;</string></plist>",
        "<plist><string><b></string></plist>",
        "<plist><integer>1.5</integer></plist>",
        "<plist><real>much</real></plist>",
        "<plist><date>2026</date></plist>",
        "<plist>words<dict/></plist>",
        &deep,
    ] {
        assert!(read(text).is_err(), "{text}");
    }
}
