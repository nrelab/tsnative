import { readFileSync } from "node:fs";

type TokenKind =
  | "Identifier"
  | "Unsupported"
  | "Number"
  | "True"
  | "False"
  | "Function"
  | "If"
  | "Else"
  | "Return"
  | "NumberType"
  | "BooleanType"
  | "LeftParen"
  | "RightParen"
  | "LeftBrace"
  | "RightBrace"
  | "Colon"
  | "Comma"
  | "Semicolon"
  | "Plus"
  | "Minus"
  | "Star"
  | "Slash"
  | "LessThan"
  | "EqualEqual"
  | "Eof";

type BinaryOperator = "Plus" | "Minus" | "Star" | "Slash" | "LessThan" | "EqualEqual";
type TypeName = "number" | "boolean";
type Value = number | boolean;

interface Token {
  kind: TokenKind;
  value?: string | number;
}

type Expression =
  | { kind: "Number"; value: number }
  | { kind: "Boolean"; value: boolean }
  | { kind: "Name"; name: string }
  | { kind: "Binary"; left: Expression; operator: BinaryOperator; right: Expression }
  | { kind: "Call"; name: string; args: Expression[] };

type Statement =
  | { kind: "Return"; value: Expression }
  | { kind: "If"; condition: Expression; thenBody: Statement[]; elseBody: Statement[] };

interface FunctionDefinition {
  name: string;
  parameters: Array<[string, TypeName]>;
  returnType: TypeName;
  body: Statement[];
}

interface FunctionSignature {
  parameters: TypeName[];
  returnType: TypeName;
}

const UNSUPPORTED = new Set([
  "any",
  "eval",
  "import",
  "export",
  "async",
  "await",
  "throw",
  "try",
  "catch",
  "for",
  "while",
  "switch",
  "class",
  "new",
  "Proxy",
  "Reflect",
]);

function fail(message: string): never {
  throw new Error(message);
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function lex(source: string): Token[] {
  const tokens: Token[] = [];
  let position = 0;
  while (position < source.length) {
    const character = source[position];
    if (/\s/.test(character)) {
      position += 1;
      continue;
    }
    let kind: TokenKind;
    let value: string | number | undefined;
    if (/[A-Za-z_]/.test(character)) {
      const start = position;
      position += 1;
      while (position < source.length && /[A-Za-z0-9_]/.test(source[position])) position += 1;
      const word = source.slice(start, position);
      if (UNSUPPORTED.has(word)) {
        tokens.push({ kind: "Unsupported", value: word });
        continue;
      }
      const keywords: Record<string, TokenKind> = {
        function: "Function",
        if: "If",
        else: "Else",
        return: "Return",
        true: "True",
        false: "False",
        number: "NumberType",
        boolean: "BooleanType",
      };
      kind = keywords[word] ?? "Identifier";
      value = word;
    } else if (/[0-9]/.test(character)) {
      const start = position;
      position += 1;
      while (position < source.length && /[0-9.]/.test(source[position])) position += 1;
      const text = source.slice(start, position);
      const parsed = Number(text);
      if (!Number.isFinite(parsed)) fail(`invalid number literal: ${text}`);
      kind = "Number";
      value = parsed;
    } else if (character === "=" && source[position + 1] === "=") {
      position += 2;
      kind = "EqualEqual";
    } else {
      const simple: Record<string, TokenKind> = {
        "(": "LeftParen",
        ")": "RightParen",
        "{": "LeftBrace",
        "}": "RightBrace",
        ":": "Colon",
        ",": "Comma",
        ";": "Semicolon",
        "+": "Plus",
        "-": "Minus",
        "*": "Star",
        "/": "Slash",
        "<": "LessThan",
      };
      kind = simple[character];
      if (kind === undefined) fail(`unexpected character: ${character}`);
      position += 1;
    }
    tokens.push({ kind, value });
  }
  tokens.push({ kind: "Eof" });
  return tokens;
}

class Parser {
  private readonly tokens: Token[];
  private position = 0;

  constructor(tokens: Token[]) {
    this.tokens = tokens;
  }

  private current(): Token {
    return this.tokens[this.position];
  }

  private take(kind: TokenKind): boolean {
    if (this.current().kind !== kind) return false;
    this.position += 1;
    return true;
  }

  private expect(kind: TokenKind): Token {
    if (!this.take(kind)) fail(`expected ${kind}`);
    return this.tokens[this.position - 1];
  }

  private rejectUnsupported(): void {
    if (this.current().kind === "Unsupported") {
      fail(`unsupported syntax: ${String(this.current().value)}`);
    }
  }

  private identifier(): string {
    if (this.current().kind !== "Identifier") fail("expected identifier");
    const value = this.current().value;
    if (typeof value !== "string") fail("expected identifier");
    this.position += 1;
    return value;
  }

  parseProgram(): FunctionDefinition[] {
    const functions: FunctionDefinition[] = [];
    while (this.current().kind !== "Eof") {
      this.rejectUnsupported();
      functions.push(this.parseFunction());
    }
    return functions;
  }

  private parseFunction(): FunctionDefinition {
    this.expect("Function");
    const name = this.identifier();
    this.expect("LeftParen");
    const parameters: Array<[string, TypeName]> = [];
    if (this.current().kind !== "RightParen") {
      for (;;) {
        const parameter = this.identifier();
        this.expect("Colon");
        parameters.push([parameter, this.parseType()]);
        if (!this.take("Comma")) break;
      }
    }
    this.expect("RightParen");
    this.expect("Colon");
    const returnType = this.parseType();
    this.expect("LeftBrace");
    const body = this.parseStatements("RightBrace");
    this.expect("RightBrace");
    return { name, parameters, returnType, body };
  }

  private parseType(): TypeName {
    if (this.current().kind === "Unsupported") {
      fail(`unsupported type or construct: ${String(this.current().value)}`);
    }
    if (this.take("NumberType")) return "number";
    if (this.take("BooleanType")) return "boolean";
    return fail("expected number or boolean type");
  }

  private parseStatements(closing: TokenKind): Statement[] {
    const statements: Statement[] = [];
    while (this.current().kind !== closing) {
      if (this.current().kind === "Eof") fail("expected closing brace");
      statements.push(this.parseStatement());
    }
    return statements;
  }

  private parseStatement(): Statement {
    this.rejectUnsupported();
    if (this.take("Return")) {
      const value = this.parseExpression();
      this.expect("Semicolon");
      return { kind: "Return", value };
    }
    if (this.take("If")) {
      this.expect("LeftParen");
      const condition = this.parseExpression();
      this.expect("RightParen");
      this.expect("LeftBrace");
      const thenBody = this.parseStatements("RightBrace");
      this.expect("RightBrace");
      let elseBody: Statement[] = [];
      if (this.take("Else")) {
        this.expect("LeftBrace");
        elseBody = this.parseStatements("RightBrace");
        this.expect("RightBrace");
      }
      return { kind: "If", condition, thenBody, elseBody };
    }
    return fail("expected return or if statement");
  }

  parseExpression(): Expression {
    return this.parseBinary(0);
  }

  private parseBinary(minimumPrecedence: number): Expression {
    let left = this.parsePrimary();
    for (;;) {
      const operator = this.binaryOperator();
      if (operator === null || operator.precedence < minimumPrecedence) break;
      this.position += 1;
      const right = this.parseBinary(operator.precedence + 1);
      left = { kind: "Binary", left, operator: operator.kind, right };
    }
    return left;
  }

  private binaryOperator(): { kind: BinaryOperator; precedence: number } | null {
    const precedence: Partial<Record<TokenKind, number>> = {
      EqualEqual: 1,
      LessThan: 1,
      Plus: 2,
      Minus: 2,
      Star: 3,
      Slash: 3,
    };
    const kind = this.current().kind;
    const value = precedence[kind];
    if (value === undefined) return null;
    return { kind: kind as BinaryOperator, precedence: value };
  }

  private parsePrimary(): Expression {
    const token = this.current();
    if (token.kind === "Number") {
      this.position += 1;
      if (typeof token.value !== "number") fail("invalid number literal");
      return { kind: "Number", value: token.value };
    }
    if (token.kind === "True" || token.kind === "False") {
      this.position += 1;
      return { kind: "Boolean", value: token.kind === "True" };
    }
    if (token.kind === "Identifier") {
      const name = this.identifier();
      if (!this.take("LeftParen")) return { kind: "Name", name };
      const args: Expression[] = [];
      if (this.current().kind !== "RightParen") {
        for (;;) {
          args.push(this.parseExpression());
          if (!this.take("Comma")) break;
        }
      }
      this.expect("RightParen");
      return { kind: "Call", name, args };
    }
    if (token.kind === "LeftParen") {
      this.position += 1;
      const expression = this.parseExpression();
      this.expect("RightParen");
      return expression;
    }
    if (token.kind === "Unsupported") fail(`unsupported syntax: ${String(token.value)}`);
    return fail("expected expression");
  }
}

function checkProgram(functions: FunctionDefinition[]): void {
  const signatures = new Map<string, FunctionSignature>();
  for (const fn of functions) {
    if (signatures.has(fn.name)) fail(`duplicate function: ${fn.name}`);
    signatures.set(fn.name, {
      parameters: fn.parameters.map(([, ty]) => ty),
      returnType: fn.returnType,
    });
  }
  const main = signatures.get("main");
  if (!main || main.parameters.length !== 0 || main.returnType !== "number") {
    fail("native programs require main(): number");
  }
  for (const fn of functions) {
    const locals = new Map<string, TypeName>();
    for (const [name, ty] of fn.parameters) {
      if (locals.has(name)) fail(`duplicate parameter: ${name}`);
      locals.set(name, ty);
    }
    checkStatements(fn.body, locals, signatures, fn.returnType);
    if (!definitelyReturns(fn.body)) fail(`function ${fn.name} may fall through without returning`);
  }
}

function checkStatements(
  statements: Statement[],
  locals: Map<string, TypeName>,
  signatures: Map<string, FunctionSignature>,
  returnType: TypeName,
): void {
  for (const statement of statements) {
    if (statement.kind === "Return") {
      if (checkExpression(statement.value, locals, signatures) !== returnType) {
        fail("return type does not match function return type");
      }
    } else {
      if (checkExpression(statement.condition, locals, signatures) !== "boolean") {
        fail("if condition must be boolean");
      }
      checkStatements(statement.thenBody, locals, signatures, returnType);
      checkStatements(statement.elseBody, locals, signatures, returnType);
    }
  }
}

function checkExpression(
  expression: Expression,
  locals: Map<string, TypeName>,
  signatures: Map<string, FunctionSignature>,
): TypeName {
  switch (expression.kind) {
    case "Number":
      return "number";
    case "Boolean":
      return "boolean";
    case "Name": {
      const type = locals.get(expression.name);
      if (type === undefined) fail(`unknown name: ${expression.name}`);
      return type;
    }
    case "Binary": {
      const left = checkExpression(expression.left, locals, signatures);
      const right = checkExpression(expression.right, locals, signatures);
      if (left !== right) fail("binary operands must have matching types");
      const numeric: BinaryOperator[] = ["Plus", "Minus", "Star", "Slash", "LessThan"];
      if (numeric.includes(expression.operator) && left !== "number") {
        fail("numeric operator requires number operands");
      }
      return expression.operator === "EqualEqual" || expression.operator === "LessThan"
        ? "boolean"
        : "number";
    }
    case "Call": {
      const signature = signatures.get(expression.name);
      if (!signature) fail(`unknown function: ${expression.name}`);
      if (expression.args.length !== signature.parameters.length) {
        fail(`function ${expression.name} expects ${signature.parameters.length} argument(s)`);
      }
      expression.args.forEach((argument, index) => {
        if (checkExpression(argument, locals, signatures) !== signature.parameters[index]) {
          fail(`argument type does not match parameter of ${expression.name}`);
        }
      });
      return signature.returnType;
    }
    default:
      return fail("unsupported expression");
  }
}

function definitelyReturns(statements: Statement[]): boolean {
  return statements.some((statement) => {
    if (statement.kind === "Return") return true;
    return (
      statement.elseBody.length > 0 &&
      definitelyReturns(statement.thenBody) &&
      definitelyReturns(statement.elseBody)
    );
  });
}

function evaluate(
  functions: FunctionDefinition[],
  name: string,
  args: Value[],
  depth: number,
): Value {
  if (depth > 256) fail("call depth exceeded");
  const fn = functions.find((candidate) => candidate.name === name);
  if (!fn) fail(`unknown function: ${name}`);
  const environment = new Map<string, Value>();
  fn.parameters.forEach(([parameter], index) => environment.set(parameter, args[index]));
  const result = evaluateStatements(functions, fn.body, environment, depth + 1);
  if (result === null) fail(`function ${name} did not return a value`);
  return result;
}

function evaluateStatements(
  functions: FunctionDefinition[],
  statements: Statement[],
  environment: Map<string, Value>,
  depth: number,
): Value | null {
  for (const statement of statements) {
    if (statement.kind === "Return") {
      return evaluateExpression(functions, statement.value, environment, depth);
    }
    const condition = evaluateExpression(functions, statement.condition, environment, depth);
    if (typeof condition !== "boolean") fail("if condition is not boolean");
    const body = condition ? statement.thenBody : statement.elseBody;
    const result = evaluateStatements(functions, body, environment, depth);
    if (result !== null) return result;
  }
  return null;
}

function evaluateExpression(
  functions: FunctionDefinition[],
  expression: Expression,
  environment: Map<string, Value>,
  depth: number,
): Value {
  switch (expression.kind) {
    case "Number":
    case "Boolean":
      return expression.value;
    case "Name": {
      const value = environment.get(expression.name);
      if (value === undefined) fail(`unknown name: ${expression.name}`);
      return value;
    }
    case "Binary": {
      const left = evaluateExpression(functions, expression.left, environment, depth);
      const right = evaluateExpression(functions, expression.right, environment, depth);
      switch (expression.operator) {
        case "Plus":
          return (left as number) + (right as number);
        case "Minus":
          return (left as number) - (right as number);
        case "Star":
          return (left as number) * (right as number);
        case "Slash":
          return (left as number) / (right as number);
        case "LessThan":
          return (left as number) < (right as number);
        case "EqualEqual":
          return left === right;
        default:
          return fail(`invalid operator: ${expression.operator}`);
      }
    }
    case "Call": {
      const args = expression.args.map((argument) =>
        evaluateExpression(functions, argument, environment, depth),
      );
      return evaluate(functions, expression.name, args, depth);
    }
    default:
      return fail("unsupported expression");
  }
}

function canonicalNumber(value: number): string {
  if (Number.isNaN(value)) return "nan";
  if (value === Infinity) return "inf";
  if (value === -Infinity) return "-inf";
  if (value === 0) return Object.is(value, -0) ? "-0" : "0";
  const [rawMantissa, rawExponent] = value.toExponential(16).split("e");
  const exponent = Number(rawExponent);
  const negative = rawMantissa.startsWith("-");
  const prefix = negative ? "-" : "";
  const absoluteMantissa = negative ? rawMantissa.slice(1) : rawMantissa;
  let digits = absoluteMantissa.replace(".", "").replace(/0+$/, "");
  if (digits.length === 0) digits = "1";
  if (exponent >= -4 && exponent < 17) {
    const point = exponent + 1;
    if (point <= 0) return `${prefix}0.${"0".repeat(-point)}${digits}`;
    if (point >= digits.length) return prefix + digits + "0".repeat(point - digits.length);
    return `${prefix}${digits.slice(0, point)}.${digits.slice(point)}`;
  }
  const exponentSign = exponent < 0 ? "-" : "+";
  const magnitude = String(Math.abs(exponent)).padStart(2, "0");
  const mantissa = digits.length === 1 ? digits : `${digits[0]}.${digits.slice(1)}`;
  return `${prefix}${mantissa}e${exponentSign}${magnitude}`;
}

function sourceFromDocument(document: string): string {
  let source = "";
  let inHeader = true;
  for (const line of document.split("\n")) {
    if (inHeader && line.startsWith("# ")) continue;
    if (inHeader && line.trim() === "") continue;
    inHeader = false;
    source += line + "\n";
  }
  return source;
}

function main(): void {
  const path = process.argv[2];
  if (!path || process.argv.length > 3) {
    process.stderr.write("usage: node main.js <fixture.ts>\n");
    process.exitCode = 2;
    return;
  }
  let document: string;
  try {
    document = readFileSync(path, "utf8");
  } catch (error) {
    process.stderr.write(`error: cannot read ${path}: ${errorMessage(error)}\n`);
    process.exitCode = 1;
    return;
  }
  try {
    const functions = new Parser(lex(sourceFromDocument(document))).parseProgram();
    checkProgram(functions);
    const value = evaluate(functions, "main", [], 0);
    if (typeof value !== "number") fail("main must return a number");
    process.stdout.write(`${canonicalNumber(value)}\n`);
  } catch (error) {
    process.stderr.write(`error: ${errorMessage(error)}\n`);
    process.exitCode = 1;
  }
}

main();
