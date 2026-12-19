# SPDX-License-Identifier: Apache-2.0

"""`ratelix_contract`: a contract crate through Rattle's front end and words step, then `ratelixc`, to EVM bytecode."""

_RATTLE_CRATES = [
    "core @rattle/library/core/src/lib.rt",
    "global @rattle/library/global/src/lib.rt",
    "alloc @rattle/library/alloc/src/lib.rt global",
    "bump @rattle/library/bump/src/lib.rt",
]

_LIBRARIES = [
    ("abi", "library/abi", ["alloc"]),
    ("bsc", "library/bsc", ["abi", "alloc"]),
]

def _crate_line(crate, folder, deps):
    return "'%s' " % " ".join([crate, "$$PWD/%s/src/lib.rt" % folder] + deps)

def ratelix_contract(name, crate, deps = ["abi", "bsc", "alloc"]):
    """Builds `crate`, the contract in this package's `src/`, into CRATE.runtime.hex, CRATE.init.hex and CRATE.sizes.json.

    The words step runs Rattle's stage0 from the checkout that `--action_env=RATTLE_ROOT` names, which takes hours
    and reads outside the sandbox, so both targets are manual.
    """
    crates = ["'%s' " % it for it in _RATTLE_CRATES]
    crates += [_crate_line(own, folder, own_deps) for own, folder, own_deps in _LIBRARIES]
    crates.append(_crate_line(crate, native.package_name(), deps))
    words = crate + ".words"

    native.genrule(
        name = name + "_words",
        srcs = native.glob(["src/**/*.rt"]) + ["//library/abi:sources", "//library/bsc:sources"],
        outs = [words],
        tools = ["//compiler/export:export.sh", "//compiler/export:files"],
        cmd = "$(location //compiler/export:export.sh) \"$$RATTLE_ROOT\" $@ " + "".join(crates),
        tags = ["manual", "no-sandbox"],
    )

    native.genrule(
        name = name,
        srcs = [words],
        outs = [crate + ".runtime.hex", crate + ".init.hex", crate + ".sizes.json"],
        tools = ["//compiler/driver/ratelixc"],
        cmd = "$(location //compiler/driver/ratelixc) $(location %s) $(RULEDIR) %s" % (words, crate),
        tags = ["manual"],
    )
