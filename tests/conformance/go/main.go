package main

import (
	"fmt"
	"math"
	"os"
	"strconv"
	"strings"
)

type token struct {
	kind   string
	text   string
	number float64
}

type expr interface{}

type numberExpr struct{ value float64 }
type booleanExpr struct{ value bool }
type nameExpr struct{ value string }
type binaryExpr struct {
	left     expr
	operator string
	right    expr
}
type callExpr struct {
	name string
	args []expr
}

type stmt interface{}

type returnStmt struct{ value expr }
type ifStmt struct {
	condition expr
	thenBody  []stmt
	elseBody  []stmt
}

type parameter struct {
	name string
	ty   string
}

type function struct {
	name       string
	parameters []parameter
	returnType string
	body       []stmt
}

type signature struct {
	parameters []string
	returnType string
}

var unsupported = map[string]bool{
	"any": true, "eval": true, "import": true, "export": true, "async": true, "await": true,
	"throw": true, "try": true, "catch": true, "for": true, "while": true, "switch": true,
	"class": true, "new": true, "Proxy": true, "Reflect": true,
}

var keywords = map[string]string{
	"function": "Function", "if": "If", "else": "Else", "return": "Return",
	"true": "True", "false": "False", "number": "NumberType", "boolean": "BooleanType",
}

func isIdentifierStart(character byte) bool {
	return character >= 'a' && character <= 'z' || character >= 'A' && character <= 'Z' || character == '_'
}

func isIdentifierPart(character byte) bool {
	return isIdentifierStart(character) || character >= '0' && character <= '9'
}

func lex(source string) ([]token, error) {
	var tokens []token
	for position := 0; position < len(source); {
		character := source[position]
		if character == ' ' || character == '\n' || character == '\r' || character == '\t' {
			position++
			continue
		}
		if isIdentifierStart(character) {
			start := position
			position++
			for position < len(source) && isIdentifierPart(source[position]) {
				position++
			}
			word := source[start:position]
			if unsupported[word] {
				tokens = append(tokens, token{kind: "Unsupported", text: word})
				continue
			}
			kind := keywords[word]
			if kind == "" {
				kind = "Identifier"
			}
			tokens = append(tokens, token{kind: kind, text: word})
			continue
		}
		if character >= '0' && character <= '9' {
			start := position
			position++
			for position < len(source) && ((source[position] >= '0' && source[position] <= '9') || source[position] == '.') {
				position++
			}
			text := source[start:position]
			number, err := strconv.ParseFloat(text, 64)
			if err != nil {
				return nil, fmt.Errorf("invalid number literal: %s", text)
			}
			tokens = append(tokens, token{kind: "Number", text: text, number: number})
			continue
		}
		if character == '=' && position+1 < len(source) && source[position+1] == '=' {
			tokens = append(tokens, token{kind: "EqualEqual"})
			position += 2
			continue
		}
		simple := map[byte]string{
			'(': "LeftParen", ')': "RightParen", '{': "LeftBrace", '}': "RightBrace",
			':': "Colon", ',': "Comma", ';': "Semicolon", '+': "Plus", '-': "Minus",
			'*': "Star", '/': "Slash", '<': "LessThan",
		}
		kind, ok := simple[character]
		if !ok {
			return nil, fmt.Errorf("unexpected character: %c", character)
		}
		tokens = append(tokens, token{kind: kind})
		position++
	}
	tokens = append(tokens, token{kind: "Eof"})
	return tokens, nil
}

type parser struct {
	tokens   []token
	position int
}

func (p *parser) current() token { return p.tokens[p.position] }

func (p *parser) take(kind string) bool {
	if p.current().kind != kind {
		return false
	}
	p.position++
	return true
}

func (p *parser) expect(kind string) (token, error) {
	if !p.take(kind) {
		return token{}, fmt.Errorf("expected %s", kind)
	}
	return p.tokens[p.position-1], nil
}

func (p *parser) rejectUnsupported() error {
	if p.current().kind == "Unsupported" {
		return fmt.Errorf("unsupported syntax: %s", p.current().text)
	}
	return nil
}

func (p *parser) identifier() (string, error) {
	if p.current().kind != "Identifier" {
		return "", fmt.Errorf("expected identifier")
	}
	value := p.current().text
	p.position++
	return value, nil
}

func (p *parser) parseProgram() ([]function, error) {
	var functions []function
	for p.current().kind != "Eof" {
		if err := p.rejectUnsupported(); err != nil {
			return nil, err
		}
		fn, err := p.parseFunction()
		if err != nil {
			return nil, err
		}
		functions = append(functions, fn)
	}
	return functions, nil
}

func (p *parser) parseFunction() (function, error) {
	if _, err := p.expect("Function"); err != nil {
		return function{}, err
	}
	name, err := p.identifier()
	if err != nil {
		return function{}, err
	}
	if _, err := p.expect("LeftParen"); err != nil {
		return function{}, err
	}
	var parameters []parameter
	if p.current().kind != "RightParen" {
		for {
			parameterName, err := p.identifier()
			if err != nil {
				return function{}, err
			}
			if _, err := p.expect("Colon"); err != nil {
				return function{}, err
			}
			ty, err := p.parseType()
			if err != nil {
				return function{}, err
			}
			parameters = append(parameters, parameter{name: parameterName, ty: ty})
			if !p.take("Comma") {
				break
			}
		}
	}
	if _, err := p.expect("RightParen"); err != nil {
		return function{}, err
	}
	if _, err := p.expect("Colon"); err != nil {
		return function{}, err
	}
	returnType, err := p.parseType()
	if err != nil {
		return function{}, err
	}
	if _, err := p.expect("LeftBrace"); err != nil {
		return function{}, err
	}
	body, err := p.parseStatements("RightBrace")
	if err != nil {
		return function{}, err
	}
	if _, err := p.expect("RightBrace"); err != nil {
		return function{}, err
	}
	return function{name: name, parameters: parameters, returnType: returnType, body: body}, nil
}

func (p *parser) parseType() (string, error) {
	if p.current().kind == "Unsupported" {
		return "", fmt.Errorf("unsupported type or construct: %s", p.current().text)
	}
	if p.take("NumberType") {
		return "number", nil
	}
	if p.take("BooleanType") {
		return "boolean", nil
	}
	return "", fmt.Errorf("expected number or boolean type")
}

func (p *parser) parseStatements(closing string) ([]stmt, error) {
	var statements []stmt
	for p.current().kind != closing {
		if p.current().kind == "Eof" {
			return nil, fmt.Errorf("expected closing brace")
		}
		statement, err := p.parseStatement()
		if err != nil {
			return nil, err
		}
		statements = append(statements, statement)
	}
	return statements, nil
}

func (p *parser) parseStatement() (stmt, error) {
	if err := p.rejectUnsupported(); err != nil {
		return nil, err
	}
	if p.take("Return") {
		value, err := p.parseExpression()
		if err != nil {
			return nil, err
		}
		if _, err := p.expect("Semicolon"); err != nil {
			return nil, err
		}
		return returnStmt{value: value}, nil
	}
	if p.take("If") {
		if _, err := p.expect("LeftParen"); err != nil {
			return nil, err
		}
		condition, err := p.parseExpression()
		if err != nil {
			return nil, err
		}
		if _, err := p.expect("RightParen"); err != nil {
			return nil, err
		}
		if _, err := p.expect("LeftBrace"); err != nil {
			return nil, err
		}
		thenBody, err := p.parseStatements("RightBrace")
		if err != nil {
			return nil, err
		}
		if _, err := p.expect("RightBrace"); err != nil {
			return nil, err
		}
		var elseBody []stmt
		if p.take("Else") {
			if _, err := p.expect("LeftBrace"); err != nil {
				return nil, err
			}
			elseBody, err = p.parseStatements("RightBrace")
			if err != nil {
				return nil, err
			}
			if _, err := p.expect("RightBrace"); err != nil {
				return nil, err
			}
		}
		return ifStmt{condition: condition, thenBody: thenBody, elseBody: elseBody}, nil
	}
	return nil, fmt.Errorf("expected return or if statement")
}

func (p *parser) parseExpression() (expr, error) { return p.parseBinary(0) }

func (p *parser) parseBinary(minimum int) (expr, error) {
	left, err := p.parsePrimary()
	if err != nil {
		return nil, err
	}
	precedence := map[string]int{
		"EqualEqual": 1, "LessThan": 1, "Plus": 2, "Minus": 2, "Star": 3, "Slash": 3,
	}
	for {
		operator := p.current().kind
		level, ok := precedence[operator]
		if !ok || level < minimum {
			break
		}
		p.position++
		right, err := p.parseBinary(level + 1)
		if err != nil {
			return nil, err
		}
		left = binaryExpr{left: left, operator: operator, right: right}
	}
	return left, nil
}

func (p *parser) parsePrimary() (expr, error) {
	current := p.current()
	switch current.kind {
	case "Number":
		p.position++
		return numberExpr{value: current.number}, nil
	case "True":
		p.position++
		return booleanExpr{value: true}, nil
	case "False":
		p.position++
		return booleanExpr{value: false}, nil
	case "Identifier":
		p.position++
		if !p.take("LeftParen") {
			return nameExpr{value: current.text}, nil
		}
		var args []expr
		if p.current().kind != "RightParen" {
			for {
				argument, err := p.parseExpression()
				if err != nil {
					return nil, err
				}
				args = append(args, argument)
				if !p.take("Comma") {
					break
				}
			}
		}
		if _, err := p.expect("RightParen"); err != nil {
			return nil, err
		}
		return callExpr{name: current.text, args: args}, nil
	case "LeftParen":
		p.position++
		expression, err := p.parseExpression()
		if err != nil {
			return nil, err
		}
		if _, err := p.expect("RightParen"); err != nil {
			return nil, err
		}
		return expression, nil
	case "Unsupported":
		return nil, fmt.Errorf("unsupported syntax: %s", current.text)
	default:
		return nil, fmt.Errorf("expected expression")
	}
}

func checkProgram(functions []function) (map[string]signature, error) {
	signatures := make(map[string]signature)
	for _, fn := range functions {
		if _, exists := signatures[fn.name]; exists {
			return nil, fmt.Errorf("duplicate function: %s", fn.name)
		}
		parameters := make([]string, 0, len(fn.parameters))
		for _, parameter := range fn.parameters {
			parameters = append(parameters, parameter.ty)
		}
		signatures[fn.name] = signature{parameters: parameters, returnType: fn.returnType}
	}
	main, ok := signatures["main"]
	if !ok || len(main.parameters) != 0 || main.returnType != "number" {
		return nil, fmt.Errorf("native programs require main(): number")
	}
	for _, fn := range functions {
		locals := make(map[string]string)
		for _, parameter := range fn.parameters {
			if _, exists := locals[parameter.name]; exists {
				return nil, fmt.Errorf("duplicate parameter: %s", parameter.name)
			}
			locals[parameter.name] = parameter.ty
		}
		if err := checkStatements(fn.body, locals, signatures, fn.returnType); err != nil {
			return nil, err
		}
		if !definitelyReturns(fn.body) {
			return nil, fmt.Errorf("function %s may fall through without returning", fn.name)
		}
	}
	return signatures, nil
}

func checkStatements(statements []stmt, locals map[string]string, signatures map[string]signature, returnType string) error {
	for _, statement := range statements {
		switch value := statement.(type) {
		case returnStmt:
			actual, err := checkExpression(value.value, locals, signatures)
			if err != nil {
				return err
			}
			if actual != returnType {
				return fmt.Errorf("return type does not match function return type")
			}
		case ifStmt:
			condition, err := checkExpression(value.condition, locals, signatures)
			if err != nil {
				return err
			}
			if condition != "boolean" {
				return fmt.Errorf("if condition must be boolean")
			}
			if err := checkStatements(value.thenBody, locals, signatures, returnType); err != nil {
				return err
			}
			if err := checkStatements(value.elseBody, locals, signatures, returnType); err != nil {
				return err
			}
		}
	}
	return nil
}

func checkExpression(expression expr, locals map[string]string, signatures map[string]signature) (string, error) {
	switch value := expression.(type) {
	case numberExpr:
		return "number", nil
	case booleanExpr:
		return "boolean", nil
	case nameExpr:
		ty, ok := locals[value.value]
		if !ok {
			return "", fmt.Errorf("unknown name: %s", value.value)
		}
		return ty, nil
	case binaryExpr:
		left, err := checkExpression(value.left, locals, signatures)
		if err != nil {
			return "", err
		}
		right, err := checkExpression(value.right, locals, signatures)
		if err != nil {
			return "", err
		}
		if left != right {
			return "", fmt.Errorf("binary operands must have matching types")
		}
		if value.operator == "Plus" || value.operator == "Minus" || value.operator == "Star" ||
			value.operator == "Slash" || value.operator == "LessThan" {
			if left != "number" {
				return "", fmt.Errorf("numeric operator requires number operands")
			}
		}
		if value.operator == "EqualEqual" || value.operator == "LessThan" {
			return "boolean", nil
		}
		return "number", nil
	case callExpr:
		signature, ok := signatures[value.name]
		if !ok {
			return "", fmt.Errorf("unknown function: %s", value.name)
		}
		if len(value.args) != len(signature.parameters) {
			return "", fmt.Errorf("function %s expects %d argument(s)", value.name, len(signature.parameters))
		}
		for index, argument := range value.args {
			actual, err := checkExpression(argument, locals, signatures)
			if err != nil {
				return "", err
			}
			if actual != signature.parameters[index] {
				return "", fmt.Errorf("argument type does not match parameter of %s", value.name)
			}
		}
		return signature.returnType, nil
	}
	return "", fmt.Errorf("invalid expression")
}

func definitelyReturns(statements []stmt) bool {
	for _, statement := range statements {
		switch value := statement.(type) {
		case returnStmt:
			return true
		case ifStmt:
			if len(value.elseBody) > 0 && definitelyReturns(value.thenBody) && definitelyReturns(value.elseBody) {
				return true
			}
		}
	}
	return false
}

func evaluate(functions []function, name string, args []any, depth int) (any, error) {
	if depth > 256 {
		return nil, fmt.Errorf("call depth exceeded")
	}
	var target *function
	for index := range functions {
		if functions[index].name == name {
			target = &functions[index]
			break
		}
	}
	if target == nil {
		return nil, fmt.Errorf("unknown function: %s", name)
	}
	environment := make(map[string]any)
	for index, parameter := range target.parameters {
		environment[parameter.name] = args[index]
	}
	result, err := evaluateStatements(functions, target.body, environment, depth+1)
	if err != nil {
		return nil, err
	}
	if result == nil {
		return nil, fmt.Errorf("function %s did not return a value", name)
	}
	return result, nil
}

func evaluateStatements(functions []function, statements []stmt, environment map[string]any, depth int) (any, error) {
	for _, statement := range statements {
		switch value := statement.(type) {
		case returnStmt:
			return evaluateExpression(functions, value.value, environment, depth)
		case ifStmt:
			condition, err := evaluateExpression(functions, value.condition, environment, depth)
			if err != nil {
				return nil, err
			}
			flag, ok := condition.(bool)
			if !ok {
				return nil, fmt.Errorf("if condition is not boolean")
			}
			body := value.elseBody
			if flag {
				body = value.thenBody
			}
			result, err := evaluateStatements(functions, body, environment, depth)
			if err != nil {
				return nil, err
			}
			if result != nil {
				return result, nil
			}
		}
	}
	return nil, nil
}

func evaluateExpression(functions []function, expression expr, environment map[string]any, depth int) (any, error) {
	switch value := expression.(type) {
	case numberExpr:
		return value.value, nil
	case booleanExpr:
		return value.value, nil
	case nameExpr:
		result, ok := environment[value.value]
		if !ok {
			return nil, fmt.Errorf("unknown name: %s", value.value)
		}
		return result, nil
	case binaryExpr:
		left, err := evaluateExpression(functions, value.left, environment, depth)
		if err != nil {
			return nil, err
		}
		right, err := evaluateExpression(functions, value.right, environment, depth)
		if err != nil {
			return nil, err
		}
		return evaluateBinary(value.operator, left, right)
	case callExpr:
		args := make([]any, 0, len(value.args))
		for _, argument := range value.args {
			result, err := evaluateExpression(functions, argument, environment, depth)
			if err != nil {
				return nil, err
			}
			args = append(args, result)
		}
		return evaluate(functions, value.name, args, depth)
	}
	return nil, fmt.Errorf("invalid expression")
}

func evaluateBinary(operator string, left any, right any) (any, error) {
	if operator == "EqualEqual" {
		return left == right, nil
	}
	leftNumber, leftOK := left.(float64)
	rightNumber, rightOK := right.(float64)
	if !leftOK || !rightOK {
		return nil, fmt.Errorf("invalid operands for binary operator")
	}
	switch operator {
	case "Plus":
		return leftNumber + rightNumber, nil
	case "Minus":
		return leftNumber - rightNumber, nil
	case "Star":
		return leftNumber * rightNumber, nil
	case "Slash":
		return leftNumber / rightNumber, nil
	case "LessThan":
		return leftNumber < rightNumber, nil
	}
	return nil, fmt.Errorf("invalid operator: %s", operator)
}

func canonicalNumber(value float64) string {
	if math.IsNaN(value) {
		return "nan"
	}
	if math.IsInf(value, 1) {
		return "inf"
	}
	if math.IsInf(value, -1) {
		return "-inf"
	}
	if value == 0 && math.Signbit(value) {
		return "-0"
	}
	return strconv.FormatFloat(value, 'g', 17, 64)
}

func sourceFromDocument(document string) string {
	var source []string
	inHeader := true
	for _, line := range strings.Split(document, "\n") {
		if inHeader && strings.HasPrefix(line, "# ") {
			continue
		}
		if inHeader && strings.TrimSpace(line) == "" {
			continue
		}
		inHeader = false
		source = append(source, line)
	}
	return strings.Join(source, "\n")
}

func run(path string) (string, error) {
	document, err := os.ReadFile(path)
	if err != nil {
		return "", fmt.Errorf("cannot read %s: %w", path, err)
	}
	tokens, err := lex(sourceFromDocument(string(document)))
	if err != nil {
		return "", err
	}
	functions, err := (&parser{tokens: tokens}).parseProgram()
	if err != nil {
		return "", err
	}
	if _, err := checkProgram(functions); err != nil {
		return "", err
	}
	result, err := evaluate(functions, "main", []any{}, 0)
	if err != nil {
		return "", err
	}
	number, ok := result.(float64)
	if !ok {
		return "", fmt.Errorf("main must return a number")
	}
	return canonicalNumber(number) + "\n", nil
}

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "usage: tsnative-conformance-go <fixture.ts>")
		os.Exit(2)
	}
	output, err := run(os.Args[1])
	if err != nil {
		fmt.Fprintf(os.Stderr, "error: %v\n", err)
		os.Exit(1)
	}
	fmt.Print(output)
}
