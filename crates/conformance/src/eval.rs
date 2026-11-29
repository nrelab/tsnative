use std::{collections::HashMap, fmt};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalError {
    pub message: String,
}

impl fmt::Display for EvalError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for EvalError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Type {
    Number,
    Boolean,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Number(f64),
    Boolean(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    LessThan,
    Equal,
}

#[derive(Debug, Clone)]
enum Expression {
    Number(f64),
    Boolean(bool),
    Name(String),
    Binary(Box<Expression>, Operator, Box<Expression>),
    Call(String, Vec<Expression>),
}

#[derive(Debug, Clone)]
enum Statement {
    Return(Expression),
    If {
        condition: Expression,
        then_body: Vec<Statement>,
        else_body: Vec<Statement>,
    },
}

#[derive(Debug, Clone)]
struct Function {
    name: String,
    parameters: Vec<(String, Type)>,
    return_type: Type,
    body: Vec<Statement>,
}

#[derive(Debug, Clone)]
struct Program {
    functions: Vec<Function>,
}

#[derive(Debug, Clone, PartialEq)]
enum TokenKind {
    Identifier(String),
    Unsupported(String),
    Number(f64),
    True,
    False,
    Function,
    If,
    Else,
    Return,
    NumberType,
    BooleanType,
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    Colon,
    Comma,
    Semicolon,
    Plus,
    Minus,
    Star,
    Slash,
    LessThan,
    EqualEqual,
    Eof,
}

#[derive(Debug, Clone)]
struct Token {
    kind: TokenKind,
}

pub fn evaluate_source(source: &str) -> Result<Value, EvalError> {
    let program = Parser::new(lex(source)?).parse_program()?;
    check_program(&program)?;
    let mut interpreter = Interpreter {
        program: &program,
        depth: 0,
    };
    interpreter.call("main", &[])
}

pub fn evaluate_program(source: &str) -> Result<f64, EvalError> {
    match evaluate_source(source)? {
        Value::Number(value) => Ok(value),
        Value::Boolean(_) => Err(error("main must return a number")),
    }
}

fn error(message: impl Into<String>) -> EvalError {
    EvalError {
        message: message.into(),
    }
}

fn lex(source: &str) -> Result<Vec<Token>, EvalError> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut position = 0;
    while position < bytes.len() {
        let byte = bytes[position];
        if byte.is_ascii_whitespace() {
            position += 1;
            continue;
        }
        let start = position;
        let kind = match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                position += 1;
                while position < bytes.len()
                    && (bytes[position].is_ascii_alphanumeric() || bytes[position] == b'_')
                {
                    position += 1;
                }
                let word = &source[start..position];
                match word {
                    "function" => TokenKind::Function,
                    "if" => TokenKind::If,
                    "else" => TokenKind::Else,
                    "return" => TokenKind::Return,
                    "true" => TokenKind::True,
                    "false" => TokenKind::False,
                    "number" => TokenKind::NumberType,
                    "boolean" => TokenKind::BooleanType,
                    "any" | "eval" | "import" | "export" | "async" | "await" | "throw" | "try"
                    | "catch" | "for" | "while" | "switch" | "class" | "new" | "Proxy"
                    | "Reflect" => TokenKind::Unsupported(word.to_owned()),
                    _ => TokenKind::Identifier(word.to_owned()),
                }
            }
            b'0'..=b'9' => {
                position += 1;
                while position < bytes.len()
                    && (bytes[position].is_ascii_digit() || bytes[position] == b'.')
                {
                    position += 1;
                }
                let text = &source[start..position];
                let value = text
                    .parse::<f64>()
                    .map_err(|_| error(format!("invalid number literal: {text}")))?;
                TokenKind::Number(value)
            }
            b'(' => {
                position += 1;
                TokenKind::LeftParen
            }
            b')' => {
                position += 1;
                TokenKind::RightParen
            }
            b'{' => {
                position += 1;
                TokenKind::LeftBrace
            }
            b'}' => {
                position += 1;
                TokenKind::RightBrace
            }
            b':' => {
                position += 1;
                TokenKind::Colon
            }
            b',' => {
                position += 1;
                TokenKind::Comma
            }
            b';' => {
                position += 1;
                TokenKind::Semicolon
            }
            b'+' => {
                position += 1;
                TokenKind::Plus
            }
            b'-' => {
                position += 1;
                TokenKind::Minus
            }
            b'*' => {
                position += 1;
                TokenKind::Star
            }
            b'/' => {
                position += 1;
                TokenKind::Slash
            }
            b'<' => {
                position += 1;
                TokenKind::LessThan
            }
            b'=' if bytes.get(position + 1) == Some(&b'=') => {
                position += 2;
                TokenKind::EqualEqual
            }
            _ => return Err(error(format!("unexpected character: {}", byte as char))),
        };
        tokens.push(Token { kind });
    }
    tokens.push(Token {
        kind: TokenKind::Eof,
    });
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            position: 0,
        }
    }

    fn parse_program(&mut self) -> Result<Program, EvalError> {
        let mut functions = Vec::new();
        while self.current_kind() != &TokenKind::Eof {
            self.reject_unsupported()?;
            functions.push(self.parse_function()?);
        }
        Ok(Program { functions })
    }

    fn parse_function(&mut self) -> Result<Function, EvalError> {
        self.expect(&TokenKind::Function)?;
        let name = self.expect_identifier()?;
        self.expect(&TokenKind::LeftParen)?;
        let mut parameters = Vec::new();
        if self.current_kind() != &TokenKind::RightParen {
            loop {
                let parameter = self.expect_identifier()?;
                self.expect(&TokenKind::Colon)?;
                let ty = self.parse_type()?;
                parameters.push((parameter, ty));
                if !self.take(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::RightParen)?;
        self.expect(&TokenKind::Colon)?;
        let return_type = self.parse_type()?;
        self.expect(&TokenKind::LeftBrace)?;
        let body = self.parse_statements(&TokenKind::RightBrace)?;
        self.expect(&TokenKind::RightBrace)?;
        Ok(Function {
            name,
            parameters,
            return_type,
            body,
        })
    }

    fn parse_statements(&mut self, closing: &TokenKind) -> Result<Vec<Statement>, EvalError> {
        let mut statements = Vec::new();
        while self.current_kind() != closing {
            if self.current_kind() == &TokenKind::Eof {
                return Err(error("expected closing brace"));
            }
            statements.push(self.parse_statement()?);
        }
        Ok(statements)
    }

    fn parse_statement(&mut self) -> Result<Statement, EvalError> {
        self.reject_unsupported()?;
        if self.take(&TokenKind::Return) {
            let value = self.parse_expression()?;
            self.expect(&TokenKind::Semicolon)?;
            return Ok(Statement::Return(value));
        }
        if self.take(&TokenKind::If) {
            self.expect(&TokenKind::LeftParen)?;
            let condition = self.parse_expression()?;
            self.expect(&TokenKind::RightParen)?;
            self.expect(&TokenKind::LeftBrace)?;
            let then_body = self.parse_statements(&TokenKind::RightBrace)?;
            self.expect(&TokenKind::RightBrace)?;
            let else_body = if self.take(&TokenKind::Else) {
                self.expect(&TokenKind::LeftBrace)?;
                let body = self.parse_statements(&TokenKind::RightBrace)?;
                self.expect(&TokenKind::RightBrace)?;
                body
            } else {
                Vec::new()
            };
            return Ok(Statement::If {
                condition,
                then_body,
                else_body,
            });
        }
        Err(error("expected return or if statement"))
    }

    fn parse_expression(&mut self) -> Result<Expression, EvalError> {
        self.parse_binary_expression(0)
    }

    fn parse_binary_expression(&mut self, minimum_precedence: u8) -> Result<Expression, EvalError> {
        let mut left = self.parse_primary()?;
        while let Some((operator, precedence)) = self.binary_operator() {
            if precedence < minimum_precedence {
                break;
            }
            self.position += 1;
            let right = self.parse_binary_expression(precedence + 1)?;
            left = Expression::Binary(Box::new(left), operator, Box::new(right));
        }
        Ok(left)
    }

    fn parse_primary(&mut self) -> Result<Expression, EvalError> {
        let token = self.tokens[self.position].clone();
        match token.kind {
            TokenKind::Number(value) => {
                self.position += 1;
                Ok(Expression::Number(value))
            }
            TokenKind::True => {
                self.position += 1;
                Ok(Expression::Boolean(true))
            }
            TokenKind::False => {
                self.position += 1;
                Ok(Expression::Boolean(false))
            }
            TokenKind::Identifier(name) => {
                self.position += 1;
                if self.take(&TokenKind::LeftParen) {
                    let mut arguments = Vec::new();
                    if self.current_kind() != &TokenKind::RightParen {
                        loop {
                            arguments.push(self.parse_expression()?);
                            if !self.take(&TokenKind::Comma) {
                                break;
                            }
                        }
                    }
                    self.expect(&TokenKind::RightParen)?;
                    Ok(Expression::Call(name, arguments))
                } else {
                    Ok(Expression::Name(name))
                }
            }
            TokenKind::LeftParen => {
                self.position += 1;
                let expression = self.parse_expression()?;
                self.expect(&TokenKind::RightParen)?;
                Ok(expression)
            }
            TokenKind::Unsupported(name) => Err(error(format!("unsupported syntax: {name}"))),
            _ => Err(error("expected expression")),
        }
    }

    fn parse_type(&mut self) -> Result<Type, EvalError> {
        let kind = self.current_kind().clone();
        match kind {
            TokenKind::NumberType => {
                self.position += 1;
                Ok(Type::Number)
            }
            TokenKind::BooleanType => {
                self.position += 1;
                Ok(Type::Boolean)
            }
            TokenKind::Unsupported(name) => {
                Err(error(format!("unsupported type or construct: {name}")))
            }
            _ => Err(error("expected number or boolean type")),
        }
    }

    fn binary_operator(&self) -> Option<(Operator, u8)> {
        match self.current_kind() {
            TokenKind::EqualEqual => Some((Operator::Equal, 1)),
            TokenKind::LessThan => Some((Operator::LessThan, 1)),
            TokenKind::Plus => Some((Operator::Add, 2)),
            TokenKind::Minus => Some((Operator::Subtract, 2)),
            TokenKind::Star => Some((Operator::Multiply, 3)),
            TokenKind::Slash => Some((Operator::Divide, 3)),
            _ => None,
        }
    }

    fn expect_identifier(&mut self) -> Result<String, EvalError> {
        match self.current_kind().clone() {
            TokenKind::Identifier(name) => {
                self.position += 1;
                Ok(name)
            }
            _ => Err(error("expected identifier")),
        }
    }

    fn expect(&mut self, expected: &TokenKind) -> Result<(), EvalError> {
        if self.current_kind() == expected {
            self.position += 1;
            Ok(())
        } else {
            Err(error(format!("expected {expected:?}")))
        }
    }

    fn take(&mut self, kind: &TokenKind) -> bool {
        if self.current_kind() == kind {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn current_kind(&self) -> &TokenKind {
        &self.tokens[self.position].kind
    }

    fn reject_unsupported(&self) -> Result<(), EvalError> {
        match self.current_kind() {
            TokenKind::Unsupported(name) => Err(error(format!("unsupported syntax: {name}"))),
            _ => Ok(()),
        }
    }
}

fn check_program(program: &Program) -> Result<(), EvalError> {
    let mut signatures = HashMap::new();
    for function in &program.functions {
        if signatures
            .insert(
                function.name.as_str(),
                (
                    function
                        .parameters
                        .iter()
                        .map(|(_, ty)| *ty)
                        .collect::<Vec<_>>(),
                    function.return_type,
                ),
            )
            .is_some()
        {
            return Err(error(format!("duplicate function: {}", function.name)));
        }
    }
    match signatures.get("main") {
        Some((parameters, Type::Number)) if parameters.is_empty() => {}
        _ => return Err(error("native programs require main(): number")),
    }

    for function in &program.functions {
        let mut locals = HashMap::new();
        for (name, ty) in &function.parameters {
            if locals.insert(name.clone(), *ty).is_some() {
                return Err(error(format!("duplicate parameter: {name}")));
            }
        }
        check_statements(&function.body, &locals, &signatures, function.return_type)?;
        if !definitely_returns(&function.body) {
            return Err(error(format!(
                "function {} may fall through without returning a value",
                function.name
            )));
        }
    }
    Ok(())
}

fn check_statements(
    statements: &[Statement],
    locals: &HashMap<String, Type>,
    signatures: &HashMap<&str, (Vec<Type>, Type)>,
    return_type: Type,
) -> Result<(), EvalError> {
    for statement in statements {
        match statement {
            Statement::Return(expression) => {
                if check_expression(expression, locals, signatures)? != return_type {
                    return Err(error("return type does not match function return type"));
                }
            }
            Statement::If {
                condition,
                then_body,
                else_body,
            } => {
                if check_expression(condition, locals, signatures)? != Type::Boolean {
                    return Err(error("if condition must be boolean"));
                }
                check_statements(then_body, locals, signatures, return_type)?;
                check_statements(else_body, locals, signatures, return_type)?;
            }
        }
    }
    Ok(())
}

fn check_expression(
    expression: &Expression,
    locals: &HashMap<String, Type>,
    signatures: &HashMap<&str, (Vec<Type>, Type)>,
) -> Result<Type, EvalError> {
    match expression {
        Expression::Number(_) => Ok(Type::Number),
        Expression::Boolean(_) => Ok(Type::Boolean),
        Expression::Name(name) => locals
            .get(name)
            .copied()
            .ok_or_else(|| error(format!("unknown name: {name}"))),
        Expression::Binary(left, operator, right) => {
            let left = check_expression(left, locals, signatures)?;
            let right = check_expression(right, locals, signatures)?;
            if left != right {
                return Err(error("binary operands must have matching types"));
            }
            match operator {
                Operator::Add
                | Operator::Subtract
                | Operator::Multiply
                | Operator::Divide
                | Operator::LessThan
                    if left != Type::Number =>
                {
                    Err(error("numeric operator requires number operands"))
                }
                Operator::LessThan => Ok(Type::Boolean),
                Operator::Add | Operator::Subtract | Operator::Multiply | Operator::Divide => {
                    Ok(Type::Number)
                }
                Operator::Equal => Ok(Type::Boolean),
            }
        }
        Expression::Call(name, arguments) => {
            let (parameters, return_type) = signatures
                .get(name.as_str())
                .ok_or_else(|| error(format!("unknown function: {name}")))?;
            if arguments.len() != parameters.len() {
                return Err(error(format!(
                    "function {name} expects {} argument(s), got {}",
                    parameters.len(),
                    arguments.len()
                )));
            }
            for (argument, expected) in arguments.iter().zip(parameters) {
                if check_expression(argument, locals, signatures)? != *expected {
                    return Err(error(format!(
                        "argument type does not match parameter of {name}"
                    )));
                }
            }
            Ok(*return_type)
        }
    }
}

fn definitely_returns(statements: &[Statement]) -> bool {
    statements.iter().any(|statement| match statement {
        Statement::Return(_) => true,
        Statement::If {
            then_body,
            else_body,
            ..
        } => {
            !else_body.is_empty() && definitely_returns(then_body) && definitely_returns(else_body)
        }
    })
}

struct Interpreter<'a> {
    program: &'a Program,
    depth: usize,
}

impl Interpreter<'_> {
    fn call(&mut self, name: &str, arguments: &[Value]) -> Result<Value, EvalError> {
        if self.depth > 256 {
            return Err(error("call depth exceeded"));
        }
        let function = self
            .program
            .functions
            .iter()
            .find(|function| function.name == name)
            .ok_or_else(|| error(format!("unknown function: {name}")))?;
        if arguments.len() != function.parameters.len() {
            return Err(error(format!("wrong argument count for {name}")));
        }
        let mut environment = HashMap::new();
        for ((parameter, _), value) in function.parameters.iter().zip(arguments) {
            environment.insert(parameter.clone(), *value);
        }
        self.depth += 1;
        let result = self.evaluate_statements(&function.body, &environment);
        self.depth -= 1;
        result?.ok_or_else(|| error(format!("function {name} did not return a value")))
    }

    fn evaluate_statements(
        &mut self,
        statements: &[Statement],
        environment: &HashMap<String, Value>,
    ) -> Result<Option<Value>, EvalError> {
        for statement in statements {
            match statement {
                Statement::Return(expression) => {
                    return Ok(Some(self.evaluate_expression(expression, environment)?));
                }
                Statement::If {
                    condition,
                    then_body,
                    else_body,
                } => match self.evaluate_expression(condition, environment)? {
                    Value::Boolean(true) => {
                        if let Some(value) = self.evaluate_statements(then_body, environment)? {
                            return Ok(Some(value));
                        }
                    }
                    Value::Boolean(false) => {
                        if let Some(value) = self.evaluate_statements(else_body, environment)? {
                            return Ok(Some(value));
                        }
                    }
                    Value::Number(_) => return Err(error("if condition is not boolean")),
                },
            }
        }
        Ok(None)
    }

    fn evaluate_expression(
        &mut self,
        expression: &Expression,
        environment: &HashMap<String, Value>,
    ) -> Result<Value, EvalError> {
        match expression {
            Expression::Number(value) => Ok(Value::Number(*value)),
            Expression::Boolean(value) => Ok(Value::Boolean(*value)),
            Expression::Name(name) => environment
                .get(name)
                .copied()
                .ok_or_else(|| error(format!("unknown name: {name}"))),
            Expression::Binary(left, operator, right) => {
                let left = self.evaluate_expression(left, environment)?;
                let right = self.evaluate_expression(right, environment)?;
                evaluate_binary(*operator, left, right)
            }
            Expression::Call(name, arguments) => {
                let arguments = arguments
                    .iter()
                    .map(|argument| self.evaluate_expression(argument, environment))
                    .collect::<Result<Vec<_>, _>>()?;
                self.call(name, &arguments)
            }
        }
    }
}

fn evaluate_binary(operator: Operator, left: Value, right: Value) -> Result<Value, EvalError> {
    match (operator, left, right) {
        (Operator::Add, Value::Number(left), Value::Number(right)) => {
            Ok(Value::Number(left + right))
        }
        (Operator::Subtract, Value::Number(left), Value::Number(right)) => {
            Ok(Value::Number(left - right))
        }
        (Operator::Multiply, Value::Number(left), Value::Number(right)) => {
            Ok(Value::Number(left * right))
        }
        (Operator::Divide, Value::Number(left), Value::Number(right)) => {
            Ok(Value::Number(left / right))
        }
        (Operator::LessThan, Value::Number(left), Value::Number(right)) => {
            Ok(Value::Boolean(left < right))
        }
        (Operator::Equal, left, right) => Ok(Value::Boolean(left == right)),
        _ => Err(error("invalid operands for binary operator")),
    }
}

#[cfg(test)]
mod tests {
    use super::{evaluate_program, evaluate_source};

    #[test]
    fn evaluates_fibonacci_recursion() {
        let source = "function fib(n: number): number { if (n < 2) { return n; } return fib(n - 1) + fib(n - 2); } function main(): number { return fib(10); }";
        assert_eq!(evaluate_program(source).unwrap(), 55.0);
    }

    #[test]
    fn rejects_unsupported_syntax() {
        let source = "function main(): number { return eval(1); }";
        assert!(evaluate_source(source).is_err());
    }
}
