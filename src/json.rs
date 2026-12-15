//! Parser JSON mínimo próprio (objetos, listas, textos, números,
//! booleanos e null) — o suficiente para ler `exemplo/flags.json` e o
//! corpo de `POST /api/avaliar` sem nenhuma crate externa.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Nulo,
    Bool(bool),
    Numero(f64),
    Texto(String),
    Lista(Vec<Valor>),
    Objeto(BTreeMap<String, Valor>),
}

impl Valor {
    pub fn get(&self, chave: &str) -> Option<&Valor> {
        match self {
            Valor::Objeto(m) => m.get(chave),
            _ => None,
        }
    }
    pub fn texto(&self) -> Option<&str> {
        match self {
            Valor::Texto(s) => Some(s),
            _ => None,
        }
    }
    pub fn bool(&self) -> Option<bool> {
        match self {
            Valor::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn numero(&self) -> Option<f64> {
        match self {
            Valor::Numero(n) => Some(*n),
            _ => None,
        }
    }
    pub fn lista(&self) -> Option<&[Valor]> {
        match self {
            Valor::Lista(l) => Some(l),
            _ => None,
        }
    }
}

pub fn analisar(entrada: &str) -> Result<Valor, String> {
    let chars: Vec<char> = entrada.chars().collect();
    let mut p = Parser { chars: &chars, pos: 0 };
    p.espacos();
    let v = p.valor()?;
    p.espacos();
    if p.pos != p.chars.len() {
        return Err(format!("lixo depois do JSON na posição {}", p.pos));
    }
    Ok(v)
}

struct Parser<'a> {
    chars: &'a [char],
    pos: usize,
}

impl Parser<'_> {
    fn espacos(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
            self.pos += 1;
        }
    }
    fn espiar(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    fn esperar(&mut self, c: char) -> Result<(), String> {
        self.espacos();
        if self.espiar() == Some(c) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("esperava '{}' na posição {}", c, self.pos))
        }
    }
    fn literal(&mut self, lit: &str, v: Valor) -> Result<Valor, String> {
        for c in lit.chars() {
            if self.espiar() != Some(c) {
                return Err(format!("literal inválido na posição {}", self.pos));
            }
            self.pos += 1;
        }
        Ok(v)
    }
    fn valor(&mut self) -> Result<Valor, String> {
        self.espacos();
        match self.espiar() {
            Some('{') => {
                self.pos += 1;
                let mut mapa = BTreeMap::new();
                self.espacos();
                if self.espiar() == Some('}') {
                    self.pos += 1;
                    return Ok(Valor::Objeto(mapa));
                }
                loop {
                    self.espacos();
                    let chave = match self.valor()? {
                        Valor::Texto(s) => s,
                        _ => return Err(format!("chave de objeto deve ser texto (posição {})", self.pos)),
                    };
                    self.esperar(':')?;
                    let v = self.valor()?;
                    mapa.insert(chave, v);
                    self.espacos();
                    match self.espiar() {
                        Some(',') => self.pos += 1,
                        Some('}') => {
                            self.pos += 1;
                            return Ok(Valor::Objeto(mapa));
                        }
                        outro => return Err(format!("esperava ',' ou '}}', achei {:?} na posição {}", outro, self.pos)),
                    }
                }
            }
            Some('[') => {
                self.pos += 1;
                let mut itens = Vec::new();
                self.espacos();
                if self.espiar() == Some(']') {
                    self.pos += 1;
                    return Ok(Valor::Lista(itens));
                }
                loop {
                    itens.push(self.valor()?);
                    self.espacos();
                    match self.espiar() {
                        Some(',') => self.pos += 1,
                        Some(']') => {
                            self.pos += 1;
                            return Ok(Valor::Lista(itens));
                        }
                        outro => return Err(format!("esperava ',' ou ']', achei {:?} na posição {}", outro, self.pos)),
                    }
                }
            }
            Some('"') => Ok(Valor::Texto(self.texto()?)),
            Some('t') => self.literal("true", Valor::Bool(true)),
            Some('f') => self.literal("false", Valor::Bool(false)),
            Some('n') => self.literal("null", Valor::Nulo),
            Some(c) if c == '-' || c.is_ascii_digit() => self.numero(),
            outro => Err(format!("valor inesperado {:?} na posição {}", outro, self.pos)),
        }
    }
    fn texto(&mut self) -> Result<String, String> {
        // assume aspas de abertura na posição atual
        self.pos += 1;
        let mut s = String::new();
        loop {
            let c = self.espiar().ok_or("texto sem fechar")?;
            self.pos += 1;
            match c {
                '"' => return Ok(s),
                '\\' => {
                    let e = self.espiar().ok_or("escape incompleto")?;
                    self.pos += 1;
                    match e {
                        '"' => s.push('"'),
                        '\\' => s.push('\\'),
                        '/' => s.push('/'),
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        'r' => s.push('\r'),
                        'b' => s.push('\u{0008}'),
                        'f' => s.push('\u{000c}'),
                        'u' => {
                            let mut codigo = 0u32;
                            for _ in 0..4 {
                                let h = self.espiar().ok_or("\\u incompleto")?;
                                self.pos += 1;
                                codigo = codigo * 16 + h.to_digit(16).ok_or("\\u inválido")?;
                            }
                            s.push(char::from_u32(codigo).unwrap_or('\u{fffd}'));
                        }
                        outro => return Err(format!("escape inválido \\{}", outro)),
                    }
                }
                c => s.push(c),
            }
        }
    }
    fn numero(&mut self) -> Result<Valor, String> {
        let inicio = self.pos;
        while let Some(c) = self.espiar() {
            if c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let trecho: String = self.chars[inicio..self.pos].iter().collect();
        trecho
            .parse::<f64>()
            .map(Valor::Numero)
            .map_err(|_| format!("número inválido: {}", trecho))
    }
}

/// Escapa um texto para embutir em JSON de saída.
pub fn escapar(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn analisa_objeto_aninhado() {
        let v = analisar(r#"{"a":[1,true,null,"xç"],"b":{"c":-2.5}}"#).unwrap();
        assert_eq!(v.get("a").unwrap().lista().unwrap().len(), 4);
        assert_eq!(v.get("b").unwrap().get("c").unwrap().numero(), Some(-2.5));
    }

    #[test]
    fn rejeita_lixo() {
        assert!(analisar("{} lixo").is_err());
        assert!(analisar("{").is_err());
        assert!(analisar("[1,]").is_err());
    }

    #[test]
    fn escapar_funciona() {
        assert_eq!(escapar("a\"b\nç"), "a\\\"b\\nç");
    }
}
