use std::{collections::HashSet, fs, path::Path};

use tsnative_conformance::{Fixture, SuiteRunner, canonical_number, evaluate_program};

const SEED: u64 = 0x5453_4E41_564D_355F;
const CASE_COUNT: usize = 64;
const MAX_SHRINKS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    LessThan,
    Equal,
}

impl Operator {
    fn symbol(self) -> &'static str {
        match self {
            Operator::Add => "+",
            Operator::Subtract => "-",
            Operator::Multiply => "*",
            Operator::Divide => "/",
            Operator::LessThan => "<",
            Operator::Equal => "==",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Node {
    Number(i64),
    Boolean(bool),
    Name(String),
    Binary(Box<Node>, Operator, Box<Node>),
    Call(String, Vec<Node>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ProgramShape {
    Composed {
        condition: Node,
        then_value: Node,
        else_value: Node,
        argument: Node,
        expression: Node,
    },
    Recursive {
        argument: Node,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GeneratedCase {
    base_name: String,
    name: String,
    shape: ProgramShape,
    source: String,
    expected: String,
    shrink_count: usize,
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }

    fn range(&mut self, low: u64, high: u64) -> u64 {
        assert!(low <= high);
        low + self.next() % (high - low + 1)
    }

    fn boolean(&mut self) -> bool {
        self.range(0, 1) == 1
    }
}

impl GeneratedCase {
    fn new(base_name: String, shape: ProgramShape) -> Self {
        let source = render_program(&shape);
        let value = evaluate_program(&source)
            .unwrap_or_else(|error| panic!("generated program must type-check: {error}\n{source}"));
        assert!(
            value.is_finite(),
            "generated program produced a non-finite value: {source}"
        );
        Self {
            name: base_name.clone(),
            base_name,
            shape,
            source,
            expected: format!("{}\n", canonical_number(value)),
            shrink_count: 0,
        }
    }

    fn shrunk_from(
        previous: &GeneratedCase,
        shape: ProgramShape,
        shrink_count: usize,
    ) -> Option<Self> {
        let source = render_program(&shape);
        let value = evaluate_program(&source).ok()?;
        if !value.is_finite() {
            return None;
        }
        Some(Self {
            base_name: previous.base_name.clone(),
            name: format!("{}-shrink-{shrink_count}", previous.base_name),
            shape,
            source,
            expected: format!("{}\n", canonical_number(value)),
            shrink_count,
        })
    }
}

fn generate_number(rng: &mut Rng, depth: usize, use_parameter: bool, allow_call: bool) -> Node {
    if depth == 0 {
        if use_parameter && rng.boolean() {
            return Node::Name("n".to_owned());
        }
        return Node::Number(rng.range(0, 10) as i64);
    }
    let maximum = if allow_call { 6 } else { 4 };
    match rng.range(0, maximum) {
        0 => {
            if use_parameter && rng.boolean() {
                Node::Name("n".to_owned())
            } else {
                Node::Number(rng.range(0, 10) as i64)
            }
        }
        1 => Node::Binary(
            Box::new(generate_number(rng, depth - 1, use_parameter, allow_call)),
            Operator::Add,
            Box::new(generate_number(rng, depth - 1, use_parameter, allow_call)),
        ),
        2 => Node::Binary(
            Box::new(generate_number(rng, depth - 1, use_parameter, allow_call)),
            Operator::Subtract,
            Box::new(generate_number(rng, depth - 1, use_parameter, allow_call)),
        ),
        3 => Node::Binary(
            Box::new(generate_number(rng, depth - 1, use_parameter, allow_call)),
            Operator::Multiply,
            Box::new(generate_number(rng, depth - 1, use_parameter, allow_call)),
        ),
        4 => Node::Binary(
            Box::new(generate_number(rng, depth - 1, use_parameter, allow_call)),
            Operator::Divide,
            Box::new(Node::Number(rng.range(1, 6) as i64)),
        ),
        _ => Node::Call(
            "choose".to_owned(),
            vec![generate_number(rng, depth - 1, use_parameter, false)],
        ),
    }
}

fn generate_boolean(rng: &mut Rng, depth: usize, use_parameter: bool) -> Node {
    if depth == 0 || rng.range(0, 3) == 0 {
        return Node::Boolean(rng.boolean());
    }
    match rng.range(0, 2) {
        0 => Node::Binary(
            Box::new(generate_number(rng, depth - 1, use_parameter, false)),
            Operator::LessThan,
            Box::new(generate_number(rng, depth - 1, use_parameter, false)),
        ),
        _ => Node::Binary(
            Box::new(generate_number(rng, depth - 1, use_parameter, false)),
            Operator::Equal,
            Box::new(generate_number(rng, depth - 1, use_parameter, false)),
        ),
    }
}

fn render_node(node: &Node) -> String {
    match node {
        Node::Number(value) => value.to_string(),
        Node::Boolean(value) => value.to_string(),
        Node::Name(name) => name.clone(),
        Node::Binary(left, operator, right) => format!(
            "({} {} {})",
            render_node(left),
            operator.symbol(),
            render_node(right)
        ),
        Node::Call(name, arguments) => format!(
            "{}({})",
            name,
            arguments
                .iter()
                .map(render_node)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn render_program(shape: &ProgramShape) -> String {
    match shape {
        ProgramShape::Composed {
            condition,
            then_value,
            else_value,
            argument: _,
            expression,
        } => format!(
            "function choose(n: number): number {{\n    if ({}) {{\n        return {};\n    }}\n    return {};\n}}\n\nfunction main(): number {{\n    return {};\n}}\n",
            render_node(condition),
            render_node(then_value),
            render_node(else_value),
            render_node(expression)
        ),
        ProgramShape::Recursive { argument } => format!(
            "function sum(n: number): number {{\n    if (n < 1) {{\n        return 0;\n    }}\n    return n + sum(n - 1);\n}}\n\nfunction main(): number {{\n    return sum({});\n}}\n",
            render_node(argument)
        ),
    }
}

fn generate_cases() -> Vec<GeneratedCase> {
    let mut random = Rng(SEED);
    let mut cases = Vec::with_capacity(CASE_COUNT);
    for index in 0..CASE_COUNT {
        let shape = match index % 4 {
            0 | 1 => {
                let argument = generate_number(&mut random, 1, false, false);
                let call = Node::Call("choose".to_owned(), vec![argument.clone()]);
                ProgramShape::Composed {
                    condition: generate_boolean(&mut random, 2, true),
                    then_value: generate_number(&mut random, 2, true, false),
                    else_value: generate_number(&mut random, 2, true, false),
                    argument,
                    expression: Node::Binary(
                        Box::new(generate_number(&mut random, 2, false, true)),
                        Operator::Add,
                        Box::new(call),
                    ),
                }
            }
            2 => {
                let argument = generate_number(&mut random, 2, false, true);
                let call = Node::Call("choose".to_owned(), vec![argument.clone()]);
                ProgramShape::Composed {
                    condition: generate_boolean(&mut random, 3, true),
                    then_value: generate_number(&mut random, 3, true, false),
                    else_value: generate_number(&mut random, 3, true, false),
                    argument,
                    expression: Node::Binary(
                        Box::new(call),
                        Operator::Multiply,
                        Box::new(Node::Number(random.range(1, 4) as i64)),
                    ),
                }
            }
            _ => ProgramShape::Recursive {
                argument: Node::Number(random.range(0, 10) as i64),
            },
        };
        cases.push(GeneratedCase::new(
            format!("property-{index:02}-compositional"),
            shape,
        ));
    }
    cases
}

fn unique_nodes(nodes: Vec<Node>) -> Vec<Node> {
    let mut seen = HashSet::new();
    nodes
        .into_iter()
        .filter(|node| seen.insert(render_node(node)))
        .collect()
}

fn shrink_node(node: &Node) -> Vec<Node> {
    let mut variants = Vec::new();
    match node {
        Node::Number(value) => {
            if *value != 0 {
                variants.push(Node::Number(0));
            }
            if *value > 1 {
                variants.push(Node::Number(1));
            }
        }
        Node::Boolean(value) => variants.push(Node::Boolean(!value)),
        Node::Name(_) => {
            variants.push(Node::Number(0));
            variants.push(Node::Number(1));
        }
        Node::Binary(left, operator, right) => {
            variants.push((**left).clone());
            variants.push((**right).clone());
            if matches!(operator, Operator::LessThan | Operator::Equal) {
                variants.push(Node::Boolean(true));
                variants.push(Node::Boolean(false));
            } else {
                variants.push(Node::Number(0));
                variants.push(Node::Number(1));
            }
            for candidate in shrink_node(left) {
                variants.push(Node::Binary(Box::new(candidate), *operator, right.clone()));
            }
            for candidate in shrink_node(right) {
                variants.push(Node::Binary(left.clone(), *operator, Box::new(candidate)));
            }
        }
        Node::Call(name, arguments) => {
            variants.push(Node::Number(0));
            variants.push(Node::Number(1));
            for (index, argument) in arguments.iter().enumerate() {
                for candidate in shrink_node(argument) {
                    let mut shrunk_arguments = arguments.clone();
                    shrunk_arguments[index] = candidate;
                    variants.push(Node::Call(name.clone(), shrunk_arguments));
                }
            }
        }
    }
    unique_nodes(variants)
}

fn shrink_shapes(shape: &ProgramShape) -> Vec<ProgramShape> {
    let mut variants = Vec::new();
    match shape {
        ProgramShape::Composed {
            condition,
            then_value,
            else_value,
            argument,
            expression,
        } => {
            for candidate in shrink_node(condition) {
                variants.push(ProgramShape::Composed {
                    condition: candidate,
                    then_value: then_value.clone(),
                    else_value: else_value.clone(),
                    argument: argument.clone(),
                    expression: expression.clone(),
                });
            }
            for candidate in shrink_node(then_value) {
                variants.push(ProgramShape::Composed {
                    condition: condition.clone(),
                    then_value: candidate,
                    else_value: else_value.clone(),
                    argument: argument.clone(),
                    expression: expression.clone(),
                });
            }
            for candidate in shrink_node(else_value) {
                variants.push(ProgramShape::Composed {
                    condition: condition.clone(),
                    then_value: then_value.clone(),
                    else_value: candidate,
                    argument: argument.clone(),
                    expression: expression.clone(),
                });
            }
            for candidate in shrink_node(argument) {
                variants.push(ProgramShape::Composed {
                    condition: condition.clone(),
                    then_value: then_value.clone(),
                    else_value: else_value.clone(),
                    argument: candidate,
                    expression: expression.clone(),
                });
            }
            for candidate in shrink_node(expression) {
                variants.push(ProgramShape::Composed {
                    condition: condition.clone(),
                    then_value: then_value.clone(),
                    else_value: else_value.clone(),
                    argument: argument.clone(),
                    expression: candidate,
                });
            }
        }
        ProgramShape::Recursive { argument } => {
            for candidate in shrink_node(argument) {
                variants.push(ProgramShape::Recursive {
                    argument: candidate,
                });
            }
        }
    }
    let original_length = render_program(shape).len();
    let mut seen = HashSet::new();
    variants
        .into_iter()
        .filter(|variant| render_program(variant).len() < original_length)
        .filter(|variant| seen.insert(render_program(variant)))
        .collect()
}

fn write_regression(
    directory: &Path,
    case: &GeneratedCase,
    error: &str,
    failures: &mut Vec<String>,
) {
    if let Err(write_error) = fs::create_dir_all(directory) {
        failures.push(format!(
            "case {} failed and regression directory could not be created: {write_error}\n{error}",
            case.name
        ));
        return;
    }
    let fixture = Fixture::from_parts(
        case.name.clone(),
        case.source.clone(),
        case.expected.clone(),
        0,
        vec![
            "property".to_owned(),
            format!("seed-{SEED:x}"),
            format!("shrink-{}", case.shrink_count),
        ],
    );
    let path = directory.join(format!("{}.ts", case.name));
    match fs::write(&path, fixture.document()) {
        Ok(()) => failures.push(format!(
            "case {} failed after {} shrink(s); preserved as {}:\n{error}",
            case.name,
            case.shrink_count,
            path.display()
        )),
        Err(write_error) => failures.push(format!(
            "case {} failed and regression fixture could not be written: {write_error}\n{error}",
            case.name
        )),
    }
}

#[test]
fn generated_cases_are_deterministic() {
    let first = generate_cases();
    let second = generate_cases();
    assert_eq!(first, second);
    assert_eq!(first.len(), CASE_COUNT);
    for case in &first {
        assert!(case.source.contains("function main(): number"));
        assert!(case.expected.ends_with('\n'));
        assert!(!case.expected.contains("nan"));
        assert!(!case.expected.contains("inf"));
    }
}

#[test]
fn shrinking_produces_smaller_cases() {
    let shape = ProgramShape::Composed {
        condition: Node::Binary(
            Box::new(Node::Name("n".to_owned())),
            Operator::LessThan,
            Box::new(Node::Number(3)),
        ),
        then_value: Node::Binary(
            Box::new(Node::Number(8)),
            Operator::Subtract,
            Box::new(Node::Name("n".to_owned())),
        ),
        else_value: Node::Number(0),
        argument: Node::Number(2),
        expression: Node::Call("choose".to_owned(), vec![Node::Number(2)]),
    };
    let case = GeneratedCase::new("property-shrink-shape".to_owned(), shape);
    let variants = shrink_shapes(&case.shape);
    assert!(!variants.is_empty());
    assert!(
        variants
            .iter()
            .all(|variant| render_program(variant).len() < case.source.len())
    );
}

#[test]
fn generated_programs_agree_across_implementations_with_shrinking() {
    let binary = Path::new(env!("CARGO_BIN_EXE_tsnative"));
    let runner = SuiteRunner::new(binary).expect("cannot initialize the conformance runner");
    let regression_directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/conformance/regressions");
    let mut failures = Vec::new();

    for original in generate_cases() {
        let mut current = original;
        let mut error =
            match runner.check_program(&current.name, &current.source, &current.expected, 0) {
                Ok(()) => continue,
                Err(error) => error,
            };
        let mut shrink_count = 0;
        loop {
            let mut improved = false;
            for shape in shrink_shapes(&current.shape) {
                let Some(candidate) = GeneratedCase::shrunk_from(&current, shape, shrink_count + 1)
                else {
                    continue;
                };
                if let Err(candidate_error) =
                    runner.check_program(&candidate.name, &candidate.source, &candidate.expected, 0)
                {
                    current = candidate;
                    error = candidate_error;
                    shrink_count += 1;
                    improved = true;
                    break;
                }
            }
            if !improved || shrink_count >= MAX_SHRINKS {
                break;
            }
        }
        write_regression(&regression_directory, &current, &error, &mut failures);
    }

    assert!(
        failures.is_empty(),
        "property failures with seed {SEED:#018x}:\n{}",
        failures.join("\n")
    );
}
