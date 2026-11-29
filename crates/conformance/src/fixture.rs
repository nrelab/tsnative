use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct Fixture {
    pub path: PathBuf,
    pub name: String,
    pub source: String,
    pub expected_stdout: String,
    pub expected_exit_code: i32,
    pub tags: Vec<String>,
}

impl Fixture {
    pub fn from_parts(
        name: String,
        source: String,
        expected_stdout: String,
        expected_exit_code: i32,
        tags: Vec<String>,
    ) -> Self {
        Self {
            path: PathBuf::from(format!("{name}.ts")),
            name,
            source,
            expected_stdout,
            expected_exit_code,
            tags,
        }
    }

    pub fn document(&self) -> String {
        format!(
            "# name: {}\n# stdout: {}\n# exit: {}\n# tags: {}\n{}",
            self.name,
            escape_header(&self.expected_stdout),
            self.expected_exit_code,
            self.tags.join(","),
            self.source
        )
    }
}

pub fn parse_document(path: &Path, document: &str) -> Result<Fixture, String> {
    let mut headers = BTreeMap::new();
    let mut source = String::new();
    let mut in_header = true;
    for line in document.split_inclusive('\n') {
        let trimmed = line.trim_end_matches('\n');
        if in_header {
            if let Some(pair) = trimmed.strip_prefix("# ") {
                let Some((key, value)) = pair.split_once(':') else {
                    return Err(format!(
                        "{}: malformed header line: {trimmed}",
                        path.display()
                    ));
                };
                headers.insert(key.trim().to_owned(), value.trim().to_owned());
                continue;
            }
            if trimmed.is_empty() {
                continue;
            }
            in_header = false;
        }
        source.push_str(line);
    }

    let required = |key: &str| -> Result<String, String> {
        headers
            .get(key)
            .cloned()
            .ok_or_else(|| format!("{}: missing # {key}: header", path.display()))
    };
    let name = required("name")?;
    let expected_stdout = unescape_header(&required("stdout")?);
    let raw_exit = required("exit")?;
    let expected_exit_code = raw_exit.parse::<i32>().map_err(|error| {
        format!(
            "{}: invalid exit value {raw_exit:?}: {error}",
            path.display()
        )
    })?;
    let tags = headers
        .get("tags")
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|tag| !tag.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    Ok(Fixture {
        path: path.to_path_buf(),
        name,
        source,
        expected_stdout,
        expected_exit_code,
        tags,
    })
}

pub fn load_fixture(path: &Path) -> Result<Fixture, String> {
    let document = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    parse_document(path, &document)
}

pub fn load_fixtures(directory: &Path) -> Result<Vec<Fixture>, String> {
    let entries = fs::read_dir(directory)
        .map_err(|error| format!("cannot read {}: {error}", directory.display()))?;
    let mut paths = entries
        .map(|entry| {
            entry
                .map(|entry| entry.path())
                .map_err(|error| format!("cannot list {}: {error}", directory.display()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    paths
        .iter()
        .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("ts"))
        .map(|path| load_fixture(path))
        .collect()
}

fn unescape_header(value: &str) -> String {
    let mut result = String::new();
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            result.push(character);
            continue;
        }
        match characters.next() {
            Some('n') => result.push('\n'),
            Some('t') => result.push('\t'),
            Some('\\') => result.push('\\'),
            Some(other) => {
                result.push('\\');
                result.push(other);
            }
            None => result.push('\\'),
        }
    }
    result
}

fn escape_header(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
}

#[cfg(test)]
mod tests {
    use super::parse_document;
    use std::path::Path;

    #[test]
    fn parses_canonical_fixture_header() {
        let document = "# name: sample\n# stdout: 55\\n\n# exit: 0\n# tags: arithmetic,control-flow\nreturn 55;\n";
        let fixture = parse_document(Path::new("sample.ts"), document).unwrap();
        assert_eq!(fixture.name, "sample");
        assert_eq!(fixture.expected_stdout, "55\n");
        assert_eq!(fixture.expected_exit_code, 0);
        assert_eq!(fixture.tags, ["arithmetic", "control-flow"]);
        assert_eq!(fixture.source, "return 55;\n");
    }
}
