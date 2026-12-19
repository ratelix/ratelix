use runner::Word;
use serde_json::{Map, Value};

use crate::hex::{prefixed_bytes, quantity_u64, quantity_word, unprefixed_bytes};

/// One line of `evm run --trace --trace.format=json`: a step before an opcode runs, or the
/// line a frame prints as it closes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Step(Step),
    Exit(Exit),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub pc: u64,
    pub op: u8,
    pub depth: usize,
    pub stack: Vec<Word>,
    pub memory: Vec<u8>,
    pub refund: u64,
    pub failed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exit {
    pub output: Vec<u8>,
    pub gas_used: u64,
    pub error: Option<String>,
}

/// Every JSON line of the tracer's output; other lines are Geth's own log messages.
pub fn parse_lines(text: &str) -> Result<Vec<Line>, String> {
    text.lines()
        .filter(|line| line.starts_with('{'))
        .map(parse_line)
        .collect()
}

pub fn parse_line(text: &str) -> Result<Line, String> {
    let value: Value = serde_json::from_str(text).map_err(|error| format!("{error}: {text}"))?;
    let object = value.as_object().ok_or_else(|| format!("not an object: {text}"))?;
    if object.contains_key("pc") {
        parse_step(object).map(Line::Step)
    } else if object.contains_key("gasUsed") {
        parse_exit(object).map(Line::Exit)
    } else {
        Err(format!("neither a step nor a frame's exit: {text}"))
    }
}

fn parse_step(object: &Map<String, Value>) -> Result<Step, String> {
    let stack = object
        .get("stack")
        .and_then(Value::as_array)
        .ok_or("a step without a stack")?
        .iter()
        .map(stack_item)
        .collect::<Result<Vec<_>, _>>()?;
    let memory = match object.get("memory").and_then(Value::as_str) {
        Some(memory) => prefixed_bytes(memory)?,
        None => Vec::new(),
    };
    Ok(Step {
        pc: number(object, "pc")?,
        op: u8::try_from(number(object, "op")?).map_err(|error| error.to_string())?,
        depth: usize::try_from(number(object, "depth")?).map_err(|error| error.to_string())?,
        stack,
        memory,
        refund: number(object, "refund")?,
        failed: error(object).is_some(),
    })
}

fn parse_exit(object: &Map<String, Value>) -> Result<Exit, String> {
    Ok(Exit {
        output: unprefixed_bytes(text(object, "output")?)?,
        gas_used: quantity_u64(text(object, "gasUsed")?)?,
        error: error(object),
    })
}

fn stack_item(item: &Value) -> Result<Word, String> {
    quantity_word(item.as_str().ok_or("a stack item is not a string")?)
}

fn number(object: &Map<String, Value>, name: &str) -> Result<u64, String> {
    object.get(name).and_then(Value::as_u64).ok_or_else(|| format!("{name} is not a count"))
}

fn text<'a>(object: &'a Map<String, Value>, name: &str) -> Result<&'a str, String> {
    object.get(name).and_then(Value::as_str).ok_or_else(|| format!("{name} is not a string"))
}

fn error(object: &Map<String, Value>) -> Option<String> {
    object
        .get("error")
        .and_then(Value::as_str)
        .filter(|error| !error.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_step() {
        let line = r#"{"pc":3,"op":85,"gas":"0x1869f","gasCost":"0x5654","memory":"0x00000000000000000000000000000000000000000000000000000000000000ff","memSize":32,"stack":["0x1","0x0"],"depth":1,"refund":0,"opName":"SSTORE"}"#;
        let Line::Step(step) = parse_line(line).unwrap() else { panic!("a step") };
        assert_eq!((step.pc, step.op, step.depth, step.refund, step.failed), (3, 0x55, 1, 0, false));
        assert_eq!(step.stack, [Word::from_low_bytes(&[1]).unwrap(), Word::ZERO]);
        assert_eq!(step.memory.len(), 32);
        assert_eq!(step.memory[31], 0xff);
    }

    #[test]
    fn reads_a_failed_step_without_memory() {
        let line = r#"{"pc":7,"op":160,"gas":"0x0","gasCost":"0x177","memSize":0,"stack":[],"depth":2,"refund":0,"opName":"LOG0","error":"out of gas"}"#;
        let Line::Step(step) = parse_line(line).unwrap() else { panic!("a step") };
        assert!(step.failed);
        assert!(step.memory.is_empty());
    }

    #[test]
    fn reads_exits() {
        let returned = parse_line(r#"{"output":"68656c6c6f","gasUsed":"0x12"}"#).unwrap();
        assert_eq!(
            returned,
            Line::Exit(Exit { output: b"hello".to_vec(), gas_used: 18, error: None })
        );
        let reverted = parse_line(r#"{"output":"82b42900","gasUsed":"0x8d4c","error":"execution reverted"}"#).unwrap();
        let Line::Exit(exit) = reverted else { panic!("an exit") };
        assert_eq!(exit.error.as_deref(), Some("execution reverted"));
    }

    #[test]
    fn skips_log_messages() {
        let text = "WARN [12-19|00:00:00.000] something\n{\"output\":\"\",\"gasUsed\":\"0x0\"}\n";
        assert_eq!(parse_lines(text).unwrap().len(), 1);
    }
}
