use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::case::CaseError;
use crate::expression::Expression;
use crate::json::{Object, list, map, members, parse_json, string, text_of, texts, typed};
use crate::trace::Status;
use crate::value::{Address, Amount, Change, Word};
use crate::write::VERSION;

const PROGRAM_MEMBERS: [&str; 5] = ["version", "program", "accounts", "deploy", "cases"];
const DEPLOY_MEMBERS: [&str; 3] = ["program", "at", "from"];
const DEPLOY_OPTIONAL: [&str; 3] = ["input", "expect", "about"];
const CASE_MEMBERS: [&str; 2] = ["name", "calls"];
const CASE_OPTIONAL: [&str; 4] = ["about", "mainnet", "deploy", "storage"];
const CALL_MEMBERS: [&str; 2] = ["from", "input"];
const CALL_OPTIONAL: [&str; 5] = ["to", "wei", "names", "expect", "about"];
const EXPECT_MEMBERS: [&str; 1] = ["outcome"];
const EXPECT_OPTIONAL: [&str; 5] = ["output", "logs", "storage", "balances", "about"];
const LOG_MEMBERS: [&str; 2] = ["topics", "data"];
const ABOUT: [&str; 1] = ["about"];

/// A program's own test cases: the accounts they name, how the program is deployed, and the cases.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub name: String,
    pub accounts: BTreeMap<String, Address>,
    pub deploy: Vec<Deploy>,
    pub cases: Vec<ProgramCase>,
}

/// Init code built from `program`, followed by `input`, run as the code of `at`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deploy {
    pub program: String,
    pub at: String,
    pub from: String,
    pub input: Expression,
    pub expect: Expect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramCase {
    pub name: String,
    pub mainnet: Vec<String>,
    pub deploy: Option<Vec<Deploy>>,
    pub storage: BTreeMap<String, BTreeMap<Word, Word>>,
    pub calls: Vec<Call>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub from: String,
    pub to: Option<String>,
    pub wei: Amount,
    pub input: Expression,
    pub names: Vec<String>,
    pub expect: Expect,
}

/// What a step must do. Only `outcome` is always checked; a member left out is not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expect {
    pub outcome: Status,
    pub output: Option<Expression>,
    pub logs: Option<Vec<ExpectedLog>>,
    pub storage: Option<BTreeMap<Word, Word>>,
    pub balances: Option<BTreeMap<String, Change>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpectedLog {
    pub topics: Vec<Expression>,
    pub data: Expression,
}

impl Default for Expect {
    fn default() -> Self {
        Self { outcome: Status::Returned, output: None, logs: None, storage: None, balances: None }
    }
}

impl Program {
    /// Every program whose init code a deployment or call needs.
    pub fn programs(&self) -> BTreeSet<String> {
        let mut programs = BTreeSet::new();
        let case_deploys = self.cases.iter().filter_map(|case| case.deploy.as_ref()).flatten();
        for deploy in self.deploy.iter().chain(case_deploys) {
            programs.insert(deploy.program.clone());
            deploy.input.programs(&mut programs);
        }
        for call in self.cases.iter().flat_map(|case| &case.calls) {
            call.input.programs(&mut programs);
        }
        programs
    }
}

pub fn parse_program(text: &str) -> Result<Program, CaseError> {
    let value = parse_json(text)?;
    let object = members(&value, "the program", &PROGRAM_MEMBERS, &ABOUT)?;
    let version = string(object, "version")?;
    if version != VERSION {
        return Err(CaseError::Version(version.to_owned()));
    }
    let cases = list(object, "cases")?.iter().map(parse_case).collect::<Result<Vec<_>, _>>()?;
    if cases.is_empty() {
        return Err(CaseError::NoCases);
    }
    Ok(Program {
        name: string(object, "program")?.to_owned(),
        accounts: parse_accounts(map(object, "accounts")?)?,
        deploy: parse_deploys(list(object, "deploy")?)?,
        cases,
    })
}

fn parse_accounts(object: &Object) -> Result<BTreeMap<String, Address>, CaseError> {
    let mut accounts = BTreeMap::new();
    let mut addresses = BTreeSet::new();
    for (name, value) in object {
        let address = Address::parse(text_of(value, "accounts")?)
            .map_err(|error| CaseError::Value { member: "accounts", error })?;
        if !addresses.insert(address) {
            return Err(CaseError::TwiceListed(address.to_hex()));
        }
        accounts.insert(name.clone(), address);
    }
    Ok(accounts)
}

fn parse_deploys(values: &[Value]) -> Result<Vec<Deploy>, CaseError> {
    values.iter().map(parse_deploy).collect()
}

fn parse_deploy(value: &Value) -> Result<Deploy, CaseError> {
    let object = members(value, "a deployment", &DEPLOY_MEMBERS, &DEPLOY_OPTIONAL)?;
    Ok(Deploy {
        program: string(object, "program")?.to_owned(),
        at: string(object, "at")?.to_owned(),
        from: string(object, "from")?.to_owned(),
        input: optional_expression(object, "input")?.unwrap_or_default(),
        expect: optional_expect(object)?,
    })
}

fn parse_case(value: &Value) -> Result<ProgramCase, CaseError> {
    let object = members(value, "a program case", &CASE_MEMBERS, &CASE_OPTIONAL)?;
    Ok(ProgramCase {
        name: string(object, "name")?.to_owned(),
        mainnet: if object.contains_key("mainnet") { texts(object, "mainnet")? } else { Vec::new() },
        deploy: object.contains_key("deploy").then(|| parse_deploys(list(object, "deploy")?)).transpose()?,
        storage: parse_storage(object)?,
        calls: list(object, "calls")?.iter().map(parse_call).collect::<Result<_, _>>()?,
    })
}

fn parse_storage(object: &Object) -> Result<BTreeMap<String, BTreeMap<Word, Word>>, CaseError> {
    let Some(value) = object.get("storage") else {
        return Ok(BTreeMap::new());
    };
    let accounts = value.as_object().ok_or(CaseError::NotObject("storage"))?;
    accounts
        .iter()
        .map(|(name, slots)| {
            let slots = slots.as_object().ok_or(CaseError::NotObject("storage"))?;
            Ok((name.clone(), parse_slots(slots)?))
        })
        .collect()
}

fn parse_slots(object: &Object) -> Result<BTreeMap<Word, Word>, CaseError> {
    let word = |text: &str| Word::parse_short(text).map_err(|error| CaseError::Value { member: "storage", error });
    object.iter().map(|(key, value)| Ok((word(key.as_str())?, word(text_of(value, "storage")?)?))).collect()
}

fn parse_call(value: &Value) -> Result<Call, CaseError> {
    let object = members(value, "a call", &CALL_MEMBERS, &CALL_OPTIONAL)?;
    Ok(Call {
        from: string(object, "from")?.to_owned(),
        to: object.get("to").map(|to| text_of(to, "to").map(str::to_owned)).transpose()?,
        wei: if object.contains_key("wei") { typed(object, "wei", Amount::parse)? } else { Amount::ZERO },
        input: optional_expression(object, "input")?.unwrap_or_default(),
        names: if object.contains_key("names") { texts(object, "names")? } else { Vec::new() },
        expect: optional_expect(object)?,
    })
}

fn optional_expect(object: &Object) -> Result<Expect, CaseError> {
    object.get("expect").map_or_else(|| Ok(Expect::default()), parse_expect)
}

fn parse_expect(value: &Value) -> Result<Expect, CaseError> {
    let object = members(value, "an expectation", &EXPECT_MEMBERS, &EXPECT_OPTIONAL)?;
    let outcome = string(object, "outcome")?;
    Ok(Expect {
        outcome: Status::parse(outcome).ok_or_else(|| CaseError::Outcome(outcome.to_owned()))?,
        output: optional_expression(object, "output")?,
        logs: object.contains_key("logs").then(|| parse_logs(list(object, "logs")?)).transpose()?,
        storage: object.contains_key("storage").then(|| parse_slots(map(object, "storage")?)).transpose()?,
        balances: object.contains_key("balances").then(|| parse_balances(map(object, "balances")?)).transpose()?,
    })
}

fn parse_logs(values: &[Value]) -> Result<Vec<ExpectedLog>, CaseError> {
    values
        .iter()
        .map(|value| {
            let object = members(value, "a log", &LOG_MEMBERS, &[])?;
            let topics = list(object, "topics")?;
            Ok(ExpectedLog {
                topics: topics.iter().map(|topic| Expression::parse(topic, "topics")).collect::<Result<_, _>>()?,
                data: Expression::parse(&object["data"], "data")?,
            })
        })
        .collect()
}

fn parse_balances(object: &Object) -> Result<BTreeMap<String, Change>, CaseError> {
    object
        .iter()
        .map(|(name, value)| {
            let change = Change::parse(text_of(value, "balances")?)
                .map_err(|error| CaseError::Value { member: "balances", error })?;
            Ok((name.clone(), change))
        })
        .collect()
}

fn optional_expression(object: &Object, member: &'static str) -> Result<Option<Expression>, CaseError> {
    object.get(member).map(|value| Expression::parse(value, member)).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expression::Part;

    const DOCUMENT: &str = include_str!("../../../docs/trace-format.md");
    const PROGRAMS: [(&str, &str); 4] = [
        ("counter", include_str!("../../../programs/counter/tests/cases.json")),
        ("token", include_str!("../../../programs/token/tests/cases.json")),
        ("curve", include_str!("../../../programs/curve/tests/cases.json")),
        ("launchpad", include_str!("../../../programs/launchpad/tests/cases.json")),
    ];

    fn documented_program() -> &'static str {
        let section = DOCUMENT.split("## Program cases").nth(1).unwrap();
        section.split("```json\n").nth(1).unwrap().split("```").next().unwrap()
    }

    #[test]
    fn reads_the_documented_program() {
        let program = parse_program(documented_program()).unwrap();
        assert_eq!(program.name, "counter");
        assert_eq!(program.deploy[0].at, "counter");
        assert_eq!(program.deploy[0].expect, Expect::default());
        let case = &program.cases[1];
        assert_eq!(case.storage["counter"][&Word::ZERO], Word::parse_short("0x05").unwrap());
        let call = &case.calls[0];
        assert_eq!(call.to, None);
        assert_eq!(call.input, Expression(vec![Part::Hex(vec![0xd0, 0x9d, 0xe0, 0x8a])]));
        assert_eq!(call.expect.outcome, Status::Returned);
        assert_eq!(call.expect.storage.as_ref().unwrap()[&Word::ZERO], Word::parse_short("0x06").unwrap());
        assert_eq!(call.expect.logs.as_ref().unwrap().len(), 1);
    }

    #[test]
    fn reads_every_programs_cases() {
        for (name, text) in PROGRAMS {
            let program = parse_program(text).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert_eq!(program.name, name);
            assert!(program.programs().contains(name), "{name} deploys itself");
        }
    }

    #[test]
    fn reads_signed_balances_and_bound_names() {
        let program = parse_program(PROGRAMS[3].1).unwrap();
        let first_buy = program.cases.iter().find(|case| case.name == "makes_the_creators_first_buy").unwrap();
        assert_eq!(first_buy.calls[0].names, ["token", "curve"]);
        let balances = first_buy.calls[1].expect.balances.as_ref().unwrap();
        assert_eq!(balances["curve"], Change::parse("+1000000000000000000").unwrap());
        assert_eq!(program.programs(), BTreeSet::from(["curve", "launchpad", "token"].map(str::to_owned)));
    }

    #[test]
    fn refuses_what_the_format_does_not_name() {
        let text = documented_program();
        let unknown = text.replacen("\"name\": \"starts_at_zero\"", "\"name\": \"starts_at_zero\", \"gas\": \"1\"", 1);
        assert_eq!(
            parse_program(&unknown),
            Err(CaseError::Unknown { place: "a program case", member: "gas".to_owned() })
        );
        let outcome = text.replacen("\"outcome\": \"returned\"", "\"outcome\": \"return\"", 1);
        assert_eq!(parse_program(&outcome), Err(CaseError::Outcome("return".to_owned())));
        let version = text.replacen("\"version\": \"1\"", "\"version\": \"2\"", 1);
        assert_eq!(parse_program(&version), Err(CaseError::Version("2".to_owned())));
    }
}
