import { readFileSync } from "node:fs";

const UNSUPPORTED = new Set([
  "any", "eval", "import", "export", "async", "await", "throw", "try", "catch",
  "for", "while", "switch", "class", "new", "Proxy", "Reflect",
]);

function fail(message) {
  throw new Error(message);
}

function lex(source) {
  const tokens = [];
  let position = 0;
  while (position < source.length) {
    const character = source[position];
    if (/\s/.test(character)) {
      position += 1;
      continue;
    }
    let kind;
    let value;
    if (/[A-Za-z_]/.test(character)) {
      const start = position;
      position += 1;
      while (position < source.length && /[A-Za-z0-9_]/.test(source[position])) position += 1;
      const word = source.slice(start, position);
      if (UNSUPPORTED.has(word)) {
        tokens.push({ kind: "Unsupported", value: word });
        continue;
      }
      const keywords = {
        function: "Function", if: "If", else: "Else", return: "Return",
        true: "True", false: "False", number: "NumberType", boolean: "BooleanType",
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
      const simple = {
        "(": "LeftParen", ")": "RightParen", "{": "LeftBrace", "}": "RightBrace",
        ":": "Colon", ",": "Comma", ";": "Semicolon", "+": "Plus", "-": "Minus",
        "*": "Star", "/": "Slash", "<": "LessThan",
      };
      if (!simple[character]) fail(`unexpected character: ${character}`);
      kind = simple[character];
      position += 1;
    }
    tokens.push({ kind, value });
  }
  tokens.push({ kind: "Eof" });
  return tokens;
}

class Parser {
  constructor(tokens) {
    this.tokens = tokens;
    this.position = 0;
  }

  current() {
    return this.tokens[this.position];
  }

  take(kind) {
    if (this.current().kind !== kind) return false;
    this.position += 1;
    return true;
  }

  expect(kind) {
    if (!this.take(kind)) fail(`expected ${kind}`);
    return this.tokens[this.position - 1];
  }

  rejectUnsupported() {
    if (this.current().kind === "Unsupported") fail(`unsupported syntax: ${this.current().value}`);
  }

  identifier() {
    if (this.current().kind !== "Identifier") fail("expected identifier");
    const value = this.current().value;
    this.position += 1;
    return value;
  }

  parseProgram() {
    const functions = [];
    while (this.current().kind !== "Eof") {
      this.rejectUnsupported();
      functions.push(this.parseFunction());
    }
    return functions;
  }

  parseFunction() {
    this.expect("Function");
    const name = this.identifier();
    this.expect("LeftParen");
    const parameters = [];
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

  parseType() {
    if (this.current().kind === "Unsupported") {
      fail(`unsupported type or construct: ${this.current().value}`);
    }
    if (this.take("NumberType")) return "number";
    if (this.take("BooleanType")) return "boolean";
    fail("expected number or boolean type");
  }

  parseStatements(closing) {
    const statements = [];
    while (this.current().kind !== closing) {
      if (this.current().kind === "Eof") fail("expected closing brace");
      statements.push(this.parseStatement());
    }
    return statements;
  }

  parseStatement() {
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
      let elseBody = [];
      if (this.take("Else")) {
        this.expect("LeftBrace");
        elseBody = this.parseStatements("RightBrace");
        this.expect("RightBrace");
      }
      return { kind: "If", condition, thenBody, elseBody };
    }
    fail("expected return or if statement");
  }

  parseExpression() {
    return this.parseBinary(0);
  }

  parseBinary(minimumPrecedence) {
    let left = this.parsePrimary();
    for (;;) {
      const operator = this.binaryOperator();
      if (!operator || operator.precedence < minimumPrecedence) break;
      this.position += 1;
      const right = this.parseBinary(operator.precedence + 1);
      left = { kind: "Binary", left, operator: operator.kind, right };
    }
    return left;
  }

  binaryOperator() {
    const precedence = {
      EqualEqual: 1, LessThan: 1, Plus: 2, Minus: 2, Star: 3, Slash: 3,
    };
    const kind = this.current().kind;
    return precedence[kind] ? { kind, precedence: precedence[kind] } : null;
  }

  parsePrimary() {
    const token = this.current();
    if (token.kind === "Number" || token.kind === "True" || token.kind === "False") {
      this.position += 1;
      return {
        kind: token.kind === "Number" ? "Number" : "Boolean",
        value: token.kind === "Number" ? token.value : token.kind === "True",
      };
    }
    if (token.kind === "Identifier") {
      this.position += 1;
      if (!this.take("LeftParen")) return { kind: "Name", name: token.value };
      const args = [];
      if (this.current().kind !== "RightParen") {
        for (;;) {
          args.push(this.parseExpression());
          if (!this.take("Comma")) break;
        }
      }
      this.expect("RightParen");
      return { kind: "Call", name: token.value, args };
    }
    if (token.kind === "LeftParen") {
      this.position += 1;
      const expression = this.parseExpression();
      this.expect("RightParen");
      return expression;
    }
    if (token.kind === "Unsupported") fail(`unsupported syntax: ${token.value}`);
    fail("expected expression");
  }
}

function checkProgram(functions) {
  const signatures = new Map();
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
    const locals = new Map();
    for (const [name, ty] of fn.parameters) {
      if (locals.has(name)) fail(`duplicate parameter: ${name}`);
      locals.set(name, ty);
    }
    checkStatements(fn.body, locals, signatures, fn.returnType);
    if (!definitelyReturns(fn.body)) fail(`function ${fn.name} may fall through without returning`);
  }
}

function checkStatements(statements, locals, signatures, returnType) {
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

function checkExpression(expression, locals, signatures) {
  switch (expression.kind) {
    case "Number": return "number";
    case "Boolean": return "boolean";
    case "Name": {
      if (!locals.has(expression.name)) fail(`unknown name: ${expression.name}`);
      return locals.get(expression.name);
    }
    case "Binary": {
      const left = checkExpression(expression.left, locals, signatures);
      const right = checkExpression(expression.right, locals, signatures);
      if (left !== right) fail("binary operands must have matching types");
      const numeric = ["Plus", "Minus", "Star", "Slash", "LessThan"].includes(expression.operator);
      if (numeric && left !== "number") fail("numeric operator requires number operands");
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
  }
}

function definitelyReturns(statements) {
  return statements.some((statement) => {
    if (statement.kind === "Return") return true;
    return statement.elseBody.length > 0
      && definitelyReturns(statement.thenBody)
      && definitelyReturns(statement.elseBody);
  });
}

function evaluate(functions, name, args, depth) {
  if (depth > 256) fail("call depth exceeded");
  const fn = functions.find((candidate) => candidate.name === name);
  if (!fn) fail(`unknown function: ${name}`);
  const environment = new Map();
  fn.parameters.forEach(([parameter], index) => environment.set(parameter, args[index]));
  const result = evaluateStatements(functions, fn.body, environment, depth + 1);
  if (result === null) fail(`function ${name} did not return a value`);
  return result;
}

function evaluateStatements(functions, statements, environment, depth) {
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

function evaluateExpression(functions, expression, environment, depth) {
  switch (expression.kind) {
    case "Number":
    case "Boolean":
      return expression.value;
    case "Name":
      if (!environment.has(expression.name)) fail(`unknown name: ${expression.name}`);
      return environment.get(expression.name);
    case "Binary": {
      const left = evaluateExpression(functions, expression.left, environment, depth);
      const right = evaluateExpression(functions, expression.right, environment, depth);
      switch (expression.operator) {
        case "Plus": return left + right;
        case "Minus": return left - right;
        case "Star": return left * right;
        case "Slash": return left / right;
        case "LessThan": return left < right;
        case "EqualEqual": return left === right;
      }
      fail(`invalid operator: ${expression.operator}`);
      break;
    }
    case "Call": {
      const args = expression.args.map((argument) =>
        evaluateExpression(functions, argument, environment, depth));
      return evaluate(functions, expression.name, args, depth);
    }
  }
}

function canonical(value) {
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

function sourceFromDocument(document) {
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

function main() {
  const path = process.argv[2];
  if (!path || process.argv.length > 3) {
    process.stderr.write("usage: node main.mjs <fixture.ts>\n");
    process.exitCode = 2;
    return;
  }
  let document;
  try {
    document = readFileSync(path, "utf8");
  } catch (error) {
    process.stderr.write(`error: cannot read ${path}: ${error.message}\n`);
    process.exitCode = 1;
    return;
  }
  try {
    const functions = new Parser(lex(sourceFromDocument(document))).parseProgram();
    checkProgram(functions);
    const value = evaluate(functions, "main", [], 0);
    if (typeof value !== "number") fail("main must return a number");
    process.stdout.write(`${canonical(value)}\n`);
  } catch (error) {
    process.stderr.write(`error: ${error.message}\n`);
    process.exitCode = 1;
  }
}

main();
