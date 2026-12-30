#[derive(Clone, Debug)]
pub struct Expression(Node);

#[derive(Clone, Debug)]
enum Node {
    Constant(f64),
    X,
    Negate(Box<Node>),
    Binary(u8, Box<Node>, Box<Node>),
    Apply(fn(f64) -> f64, Box<Node>),
}

impl Expression {
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.len() > 256 {
            return Err("function.expr: выражение длиннее 256 байт".into());
        }
        let mut parser = Parser { rest: text };
        let expr = parser.expr(0)?;
        if !parser.rest.trim().is_empty() {
            return Err(format!(
                "function.expr: неожиданный остаток {:?}",
                parser.rest.trim()
            ));
        }
        Ok(Self(expr))
    }

    pub fn at(&self, x: f64) -> f64 {
        self.0.at(x)
    }
}

impl Node {
    fn at(&self, x: f64) -> f64 {
        match self {
            Self::Constant(n) => *n,
            Self::X => x,
            Self::Negate(value) => -value.at(x),
            Self::Apply(function, value) => function(value.at(x)),
            Self::Binary(op, a, b) => {
                let (a, b) = (a.at(x), b.at(x));
                match op {
                    b'+' => a + b,
                    b'-' => a - b,
                    b'*' => a * b,
                    b'/' => a / b,
                    b'^' => a.powf(b),
                    _ => unreachable!(),
                }
            }
        }
    }
}

struct Parser<'a> {
    rest: &'a str,
}

impl Parser<'_> {
    fn peek(&mut self) -> Option<u8> {
        self.rest = self.rest.trim_start();
        self.rest.bytes().next()
    }

    fn consume(&mut self, byte: u8) -> bool {
        if self.peek() != Some(byte) {
            return false;
        }
        self.rest = &self.rest[1..];
        true
    }

    fn expr(&mut self, min: u8) -> Result<Node, String> {
        let mut left = if self.consume(b'-') {
            Node::Negate(Box::new(self.expr(5)?))
        } else if self.consume(b'+') {
            self.expr(5)?
        } else {
            self.atom()?
        };
        while let Some(op) = self.peek() {
            let (lower, upper) = match op {
                b'+' | b'-' => (1, 2),
                b'*' | b'/' => (3, 4),
                b'^' => (5, 5),
                _ => break,
            };
            if lower < min {
                break;
            }
            self.rest = &self.rest[1..];
            left = Node::Binary(op, Box::new(left), Box::new(self.expr(upper)?));
        }
        Ok(left)
    }

    fn group(&mut self) -> Result<Node, String> {
        let value = self.expr(0)?;
        if !self.consume(b')') {
            return Err("function.expr: ожидаю )".into());
        }
        Ok(value)
    }

    fn atom(&mut self) -> Result<Node, String> {
        if self.consume(b'(') {
            return self.group();
        }
        let token = self.peek().unwrap_or_default();
        let length = if token.is_ascii_alphabetic() {
            self.rest
                .bytes()
                .take_while(u8::is_ascii_alphabetic)
                .count()
        } else {
            self.rest
                .bytes()
                .take_while(|b| b.is_ascii_digit() || *b == b'.')
                .count()
        };
        if length == 0 {
            return Err("function.expr: ожидаю число, x или вызов функции".into());
        }
        let name = &self.rest[..length];
        self.rest = &self.rest[length..];
        if !token.is_ascii_alphabetic() {
            return name
                .parse()
                .map(Node::Constant)
                .map_err(|_| format!("function.expr: неверное число {name}"));
        }
        let function: fn(f64) -> f64 = match name {
            "x" => return Ok(Node::X),
            "pi" => return Ok(Node::Constant(std::f64::consts::PI)),
            "e" => return Ok(Node::Constant(std::f64::consts::E)),
            "sin" => f64::sin,
            "cos" => f64::cos,
            "tan" => f64::tan,
            "sqrt" => f64::sqrt,
            "abs" => f64::abs,
            "ln" => f64::ln,
            "exp" => f64::exp,
            _ => return Err(format!("function.expr: неизвестное имя {name}")),
        };
        if !self.consume(b'(') {
            return Err(format!("function.expr: ожидаю ( после {name}"));
        }
        Ok(Node::Apply(function, Box::new(self.group()?)))
    }
}

#[cfg(test)]
mod tests {
    use super::Expression;

    #[test]
    fn respects_power_and_unary_precedence() {
        let expr = Expression::parse("-x^2 + 2^3^2 + sin(pi / 2)").unwrap();
        assert_eq!(expr.at(2.0), 509.0);
        assert_eq!(Expression::parse("2^-2").unwrap().at(0.0), 0.25);
        assert!(Expression::parse("os(x)").is_err());
        assert!(Expression::parse("sin(x").is_err());
    }
}
