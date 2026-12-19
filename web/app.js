// BNB and every launched token use 18 decimals.
const DECIMALS = 18;
const BASE_UNIT = 10n ** BigInt(DECIMALS);
const MAX_UINT256 = (1n << 256n) - 1n;
const WORD_BYTES = 32;
const WORD_HEX_DIGITS = WORD_BYTES * 2;
const ADDRESS_HEX_DIGITS = 40;
const BASIS_POINTS = 10_000n;

const NAME_MAX_BYTES = 32;
const SYMBOL_MAX_BYTES = 12;
const LAUNCH_PAGE_SIZE = 50;
const LIST_POLL_MS = 10_000;
const TOKEN_POLL_MS = 5_000;
const RECEIPT_POLL_MS = 2_000;
const RECEIPT_TIMEOUT_MS = 180_000;
const QUOTE_DELAY_MS = 300;
const DEFAULT_SLIPPAGE_BPS = 100;
const SLIPPAGE_STORAGE_KEY = "ratelix.slippageBps";
const COMPACT_FROM = 1_000_000;
const HTTP_NOT_FOUND = 404;
const RECEIPT_SUCCESS = "0x1";
const PROVED = "proved";
const NOT_READ = "–";
const TRADE_SHOWS_LATER = "The trade shows below once the server sees it.";
const BALANCE_NOT_READ = "Couldn't read your balance from the wallet. Try again.";

// Error codes from EIP-1193 and EIP-3326.
const WALLET_ERROR = { userRejected: 4001, requestPending: -32002, unknownChain: 4902 };

const SELECTORS = {
  "launch(string,string,bytes32,uint256)": "689df407",
  "buy(uint256)": "d96a094a",
  "sell(uint256,uint256)": "d79875eb",
  "approve(address,uint256)": "095ea7b3",
  "allowance(address,address)": "dd62ed3e",
  "balanceOf(address)": "70a08231",
};

// keccak256("Launched(address,address,address,string,string)")
const LAUNCHED_TOPIC = "0xc5a807b0033def274292e9d3ba676e6fcfb69d9d383ccf9b69112237bd95def9";

const CHAINS = {
  56: {
    chainName: "BNB Smart Chain",
    nativeCurrency: { name: "BNB", symbol: "BNB", decimals: DECIMALS },
    rpcUrls: ["https://bsc-dataseed.bnbchain.org"],
  },
  97: {
    chainName: "BNB Smart Chain Testnet",
    nativeCurrency: { name: "tBNB", symbol: "tBNB", decimals: DECIMALS },
    rpcUrls: ["https://data-seed-prebsc-1-s1.bnbchain.org:8545"],
  },
};

const TRADE_KINDS = ["buy", "sell"];

const QUOTES = {
  buy: { parameter: "buyWei", field: "tokens", format: (tokens) => formatTokens(tokens, state.token?.symbol ?? "") },
  sell: { parameter: "sellTokens", field: "wei", format: formatBnb },
};

const ADDRESS_PATTERN = /^0x[0-9a-fA-F]{40}$/;
const BYTES32_PATTERN = /^0x[0-9a-fA-F]{64}$/;
const WORD_PREFIX_PATTERN = /^0x[0-9a-fA-F]{64}/;
const DIGITS_PATTERN = /^\d+$/;
const AMOUNT_PATTERN = /^(\d+\.?\d*|\.\d+)$/;
const WEB_URL_PATTERN = /^https?:\/\/[^\s]+$/;

const FIGURE_FORMAT = new Intl.NumberFormat("en-US", { maximumFractionDigits: 4 });
const SMALL_FORMAT = new Intl.NumberFormat("en-US", { maximumSignificantDigits: 4 });
const COMPACT_FORMAT = new Intl.NumberFormat("en-US", { notation: "compact", maximumFractionDigits: 2 });
const PERCENT_FORMAT = new Intl.NumberFormat("en-US", { maximumFractionDigits: 1 });
const INTEGER_FORMAT = new Intl.NumberFormat("en-US");
const UTF8 = new TextEncoder();

const state = {
  config: null,
  account: null,
  chainId: null,
  launchLimit: LAUNCH_PAGE_SIZE,
  tokenAddress: null,
  token: null,
  holdings: null,
  slippageBps: DEFAULT_SLIPPAGE_BPS,
  quotes: { buy: null, sell: null },
  quoteRequests: { buy: 0, sell: 0 },
  snapshots: {},
};

class UserError extends Error {
  constructor(message, link = null) {
    super(message);
    this.link = link;
  }
}

class ApiError extends UserError {
  constructor(status) {
    super(`The Ratelix server answered with status ${status}.`);
    this.status = status;
  }
}

function plainMessage(error) {
  if (error instanceof UserError) return error.message;
  if (error?.code === WALLET_ERROR.userRejected) return "You declined the request in your wallet.";
  if (error?.code === WALLET_ERROR.requestPending) return "Your wallet has a request waiting. Open it to answer.";
  const detail = String(error?.data?.message ?? error?.message ?? "");
  if (/insufficient funds/i.test(detail)) return "Your wallet doesn't hold enough BNB for this amount and its gas.";
  if (/revert/i.test(detail)) {
    return "The contract would refuse this. The price may have moved, or the amount is outside what it allows.";
  }
  return detail ? `Something went wrong: ${detail}` : "Something went wrong. Please try again.";
}

function find(selector) {
  const node = document.querySelector(selector);
  if (!node) throw new Error(`The page has no element ${selector}`);
  return node;
}

function bound(name) {
  return find(`[data-bind="${name}"]`);
}

function setText(name, text) {
  bound(name).textContent = text;
}

function createElement(tag, { className, text, attributes = {} } = {}, children = []) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
  node.append(...children);
  return node;
}

function createLink(href, content) {
  const attributes = { href, target: "_blank", rel: "noopener noreferrer" };
  return createElement("a", { attributes }, Array.isArray(content) ? content : [content]);
}

function showNotice(message, { kind = "info", link = null } = {}) {
  const notice = find(".notice");
  notice.replaceChildren(message);
  if (link) notice.append(" ", createLink(link.href, link.text));
  notice.dataset.kind = kind;
  notice.hidden = false;
}

function showError(error) {
  showNotice(plainMessage(error), { kind: "error", link: error?.link ?? null });
}

async function runAction(button, action) {
  button.disabled = true;
  try {
    await action();
  } catch (error) {
    showError(error);
  } finally {
    button.disabled = false;
  }
}

function bindSubmit(form, submit) {
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    runAction(form.querySelector('[type="submit"]'), () => submit(form));
  });
}

function bindClick(action, handler) {
  const button = find(`[data-action="${action}"]`);
  button.addEventListener("click", () => runAction(button, handler));
}

function fieldValue(form, name) {
  return form.elements.namedItem(name).value.trim();
}

function sleep(milliseconds) {
  return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

function pollEvery(task, intervalMs, statusName) {
  const run = async () => {
    if (!document.hidden) await runPoll(task, statusName);
    setTimeout(run, intervalMs);
  };
  run();
}

async function runPoll(task, statusName) {
  const status = bound(statusName);
  try {
    await task();
    status.hidden = true;
  } catch (error) {
    status.textContent = plainMessage(error);
    status.hidden = false;
  }
}

function changedSinceLastRender(key, raw) {
  const snapshot = JSON.stringify(raw);
  if (state.snapshots[key] === snapshot) return false;
  state.snapshots[key] = snapshot;
  return true;
}

function parseAmount(text) {
  if (!AMOUNT_PATTERN.test(text)) throw new UserError("Enter an amount as a plain number, such as 0.5.");
  const [whole, fraction = ""] = text.split(".");
  if (fraction.length > DECIMALS) throw new UserError(`Use at most ${DECIMALS} decimal places.`);
  const value = BigInt(whole || "0") * BASE_UNIT + BigInt(fraction.padEnd(DECIMALS, "0"));
  if (value > MAX_UINT256) throw new UserError("That amount is too large.");
  return value;
}

function requirePositive(value) {
  if (value === 0n) throw new UserError("Enter an amount above zero.");
  return value;
}

function toDecimalText(value) {
  const whole = value / BASE_UNIT;
  const fraction = (value % BASE_UNIT).toString().padStart(DECIMALS, "0").replace(/0+$/, "");
  return fraction ? `${whole}.${fraction}` : whole.toString();
}

function formatUnits(value) {
  const number = Number(toDecimalText(value));
  if (number === 0) return "0";
  if (number < 1) return SMALL_FORMAT.format(number);
  if (number >= COMPACT_FROM) return COMPACT_FORMAT.format(number);
  return FIGURE_FORMAT.format(number);
}

function formatBnb(wei) {
  return `${formatUnits(wei)} BNB`;
}

function formatTokens(tokens, symbol) {
  return `${formatUnits(tokens)} ${symbol}`;
}

function progressPercent(raisedWei, thresholdWei) {
  if (thresholdWei === 0n) return 0;
  return Math.min(100, Number((raisedWei * 1000n) / thresholdWei) / 10);
}

function shortHex(hex) {
  return `${hex.slice(0, 6)}…${hex.slice(-4)}`;
}

function unreadable(what) {
  return new UserError(`Got ${what} this page can't read.`);
}

function requireObject(value) {
  if (value === null || typeof value !== "object") throw unreadable("a reply");
  return value;
}

function parseAddress(value) {
  if (typeof value !== "string" || !ADDRESS_PATTERN.test(value)) throw unreadable("an address");
  return value.toLowerCase();
}

function parseBytes32(value) {
  if (typeof value !== "string" || !BYTES32_PATTERN.test(value)) throw unreadable("a transaction hash");
  return value.toLowerCase();
}

function parseBaseUnits(value) {
  if (typeof value !== "string" || !DIGITS_PATTERN.test(value)) throw unreadable("an amount");
  return BigInt(value);
}

function parseCount(value) {
  const text = typeof value === "number" ? String(value) : value;
  if (typeof text !== "string" || !DIGITS_PATTERN.test(text)) throw unreadable("a number");
  return Number(text);
}

function parseText(value) {
  if (typeof value !== "string") throw unreadable("a text field");
  return value;
}

function parseBoolean(value) {
  if (typeof value !== "boolean") throw unreadable("a yes-or-no field");
  return value;
}

function parseWebUrl(value) {
  if (typeof value !== "string" || !WEB_URL_PATTERN.test(value)) throw unreadable("an explorer address");
  return value.replace(/\/+$/, "");
}

function parseList(value, parseItem) {
  if (!Array.isArray(value)) throw unreadable("a list");
  return value.map((item) => parseItem(requireObject(item)));
}

function parseConfig(raw) {
  return {
    chainId: parseCount(raw.chainId),
    factory: parseAddress(raw.factory),
    explorer: parseWebUrl(raw.explorer),
  };
}

function parseLaunch(raw) {
  return {
    token: parseAddress(raw.token),
    curve: parseAddress(raw.curve),
    creator: parseAddress(raw.creator),
    name: parseText(raw.name),
    symbol: parseText(raw.symbol),
    raisedWei: parseBaseUnits(raw.raisedWei),
    thresholdWei: parseBaseUnits(raw.thresholdWei),
    graduated: parseBoolean(raw.graduated),
    priceWeiPerToken: parseBaseUnits(raw.priceWeiPerToken),
    launchedBlock: parseCount(raw.launchedBlock),
  };
}

function parseLaunchPage(raw) {
  return { total: parseCount(raw.total), items: parseList(raw.items, parseLaunch) };
}

function parseTrade(raw) {
  if (raw.kind !== "buy" && raw.kind !== "sell") throw unreadable("a trade");
  return {
    kind: raw.kind,
    trader: parseAddress(raw.trader),
    wei: parseBaseUnits(raw.wei),
    tokens: parseBaseUnits(raw.tokens),
    block: parseCount(raw.block),
    tx: parseBytes32(raw.tx),
  };
}

function parsePromise(raw) {
  return { id: parseText(raw.id), sentence: parseText(raw.sentence), status: parseText(raw.status) };
}

function parseTokenDetail(raw) {
  return {
    ...parseLaunch(raw),
    supply: parseBaseUnits(raw.supply),
    reservesWei: parseBaseUnits(raw.reservesWei),
    reservesTokens: parseBaseUnits(raw.reservesTokens),
    pair: raw.pair === null ? null : parseAddress(raw.pair),
    trades: parseList(raw.trades, parseTrade),
    promises: parseList(raw.promises, parsePromise),
  };
}

async function fetchJson(path) {
  let response;
  try {
    response = await fetch(path, { headers: { Accept: "application/json" } });
  } catch {
    throw new UserError("Can't reach the Ratelix server. Check your connection.");
  }
  if (!response.ok) throw new ApiError(response.status);
  try {
    return requireObject(await response.json());
  } catch {
    throw unreadable("a reply");
  }
}

function encodeCall(signature, values) {
  const selector = SELECTORS[signature];
  if (!selector) throw new Error(`No selector is known for ${signature}`);
  return `0x${selector}${encodeArguments(parameterTypes(signature), values)}`;
}

function parameterTypes(signature) {
  const list = signature.slice(signature.indexOf("(") + 1, -1);
  return list ? list.split(",") : [];
}

function encodeArguments(types, values) {
  const headBytes = types.length * WORD_BYTES;
  let head = "";
  let tail = "";
  types.forEach((type, index) => {
    if (type === "string") {
      head += encodeUint(BigInt(headBytes + tail.length / 2));
      tail += encodeString(values[index]);
      return;
    }
    head += encodeStatic(type, values[index]);
  });
  return head + tail;
}

function encodeStatic(type, value) {
  switch (type) {
    case "uint256":
      return encodeUint(value);
    case "address":
      return encodeAddress(value);
    case "bytes32":
      return encodeBytes32(value);
    default:
      throw new Error(`No encoder for the ABI type ${type}`);
  }
}

function encodeUint(value) {
  if (typeof value !== "bigint" || value < 0n || value > MAX_UINT256) throw new RangeError(`Not a uint256: ${value}`);
  return value.toString(16).padStart(WORD_HEX_DIGITS, "0");
}

function encodeAddress(address) {
  if (!ADDRESS_PATTERN.test(address)) throw new RangeError(`Not an address: ${address}`);
  return address.slice(2).toLowerCase().padStart(WORD_HEX_DIGITS, "0");
}

function encodeBytes32(value) {
  if (!BYTES32_PATTERN.test(value)) throw new RangeError(`Not a bytes32: ${value}`);
  return value.slice(2).toLowerCase();
}

function encodeString(text) {
  const bytes = UTF8.encode(text);
  const data = bytesToHex(bytes);
  const paddedLength = Math.ceil(data.length / WORD_HEX_DIGITS) * WORD_HEX_DIGITS;
  return encodeUint(BigInt(bytes.length)) + data.padEnd(paddedLength, "0");
}

function bytesToHex(bytes) {
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function decodeUint(hex) {
  if (typeof hex !== "string" || !WORD_PREFIX_PATTERN.test(hex)) throw unreadable("an answer from the chain");
  return BigInt(hex.slice(0, 2 + WORD_HEX_DIGITS));
}

function toQuantity(value) {
  return `0x${value.toString(16)}`;
}

function randomSalt() {
  return `0x${bytesToHex(crypto.getRandomValues(new Uint8Array(WORD_BYTES)))}`;
}

function requireConfig() {
  if (!state.config) throw new UserError("This page hasn't loaded its settings from the server. Reload to try again.");
  return state.config;
}

function explorerUrl(kind, id) {
  return `${requireConfig().explorer}/${kind}/${id}`;
}

function transactionLink(hash) {
  return { href: explorerUrl("tx", parseBytes32(hash)), text: "View on the explorer" };
}

function chainName(chainId) {
  return CHAINS[chainId]?.chainName ?? `Chain ${chainId}`;
}

function tokenPageUrl(address) {
  return `/token.html?address=${address}`;
}

async function loadConfig() {
  state.config = parseConfig(await fetchJson("/api/config"));
  setText("network", chainName(state.config.chainId));
}

function walletProvider() {
  if (!window.ethereum) throw new UserError("No wallet found in this browser. Install one, then reload.");
  return window.ethereum;
}

function walletRequest(method, params = []) {
  return walletProvider().request({ method, params });
}

async function readChainId() {
  return Number(BigInt(await walletRequest("eth_chainId")));
}

function onRightChain() {
  return state.config !== null && state.chainId === state.config.chainId;
}

async function restoreWallet() {
  if (!window.ethereum) return;
  const [accounts, chainId] = await Promise.all([walletRequest("eth_accounts"), readChainId()]);
  state.account = accounts[0]?.toLowerCase() ?? null;
  state.chainId = chainId;
  window.ethereum.on?.("accountsChanged", onAccountsChanged);
  window.ethereum.on?.("chainChanged", onChainChanged);
  walletChanged();
}

function onAccountsChanged(accounts) {
  state.account = accounts[0]?.toLowerCase() ?? null;
  walletChanged();
}

function onChainChanged(chainId) {
  state.chainId = Number(BigInt(chainId));
  walletChanged();
}

function walletChanged() {
  renderWallet();
  if (state.token) refreshHoldings();
}

function renderWallet() {
  const button = find('[data-action="connect"]');
  const ready = Boolean(state.account) && onRightChain();
  button.classList.toggle("key-address", ready);
  if (!state.account) button.textContent = "Connect wallet";
  else if (!ready) button.textContent = "Switch network";
  else button.textContent = shortHex(state.account);
}

async function connectWallet() {
  const accounts = await walletRequest("eth_requestAccounts");
  if (!accounts?.[0]) throw new UserError("Your wallet shared no account.");
  state.account = accounts[0].toLowerCase();
  walletChanged();
}

async function ensureChain() {
  const { chainId } = requireConfig();
  state.chainId = await readChainId();
  if (onRightChain()) return;
  try {
    await walletRequest("wallet_switchEthereumChain", [{ chainId: toQuantity(BigInt(chainId)) }]);
  } catch (error) {
    if (error?.code !== WALLET_ERROR.unknownChain) throw error;
    await walletRequest("wallet_addEthereumChain", [addChainRequest()]);
  }
  state.chainId = await readChainId();
  if (!onRightChain()) throw new UserError(`Your wallet is on another network. Switch it to ${chainName(chainId)}.`);
  walletChanged();
}

function addChainRequest() {
  const { chainId, explorer } = requireConfig();
  const chain = CHAINS[chainId];
  if (!chain) throw new UserError(`Your wallet doesn't know chain ${chainId}. Add it in your wallet, then try again.`);
  return { chainId: toQuantity(BigInt(chainId)), ...chain, blockExplorerUrls: [explorer] };
}

async function ensureReady() {
  requireConfig();
  if (!state.account) await connectWallet();
  await ensureChain();
}

async function connectFromButton() {
  await ensureReady();
  showNotice(`Connected as ${shortHex(state.account)} on ${chainName(state.chainId)}.`);
}

async function readUint(to, data) {
  return decodeUint(await walletRequest("eth_call", [{ to, data }, "latest"]));
}

async function sendTransaction({ to, data, value = 0n }, label) {
  showNotice(`${label}: confirm in your wallet.`);
  const params = [{ from: state.account, to, data, value: toQuantity(value) }];
  const hash = await walletRequest("eth_sendTransaction", params);
  showNotice(`${label}: sent, waiting for the chain.`, { link: transactionLink(hash) });
  const receipt = await waitForReceipt(hash);
  if (receipt.status !== RECEIPT_SUCCESS) {
    throw new UserError(`${label}: the chain reverted it, and only the gas was spent.`, transactionLink(hash));
  }
  return receipt;
}

async function waitForReceipt(hash) {
  const deadline = Date.now() + RECEIPT_TIMEOUT_MS;
  while (Date.now() < deadline) {
    const receipt = await walletRequest("eth_getTransactionReceipt", [hash]);
    if (receipt) return receipt;
    await sleep(RECEIPT_POLL_MS);
  }
  throw new UserError(
    "No receipt after three minutes. The transaction may still go through; check it on the explorer.",
    transactionLink(hash),
  );
}

function bindLaunchesPage() {
  bindSubmit(find('[data-form="launch"]'), submitLaunch);
  bindClick("more", showMoreLaunches);
}

function beginLaunchesPage() {
  renderFactoryLink();
  pollEvery(refreshLaunches, LIST_POLL_MS, "list-status");
}

function renderFactoryLink() {
  const { factory } = requireConfig();
  bound("factory").replaceChildren("Factory: ", createLink(explorerUrl("address", factory), shortHex(factory)));
}

async function showMoreLaunches() {
  state.launchLimit += LAUNCH_PAGE_SIZE;
  await refreshLaunches();
}

async function refreshLaunches() {
  const raw = await fetchJson(`/api/launches?offset=0&limit=${state.launchLimit}`);
  const page = parseLaunchPage(raw);
  if (changedSinceLastRender("launches", raw)) renderLaunches(page);
}

function renderLaunches({ total, items }) {
  setText("launch-total", `${INTEGER_FORMAT.format(total)} ${total === 1 ? "launch" : "launches"}`);
  bound("launch-list").replaceChildren(...items.map(launchRow));
  bound("launch-empty").hidden = items.length > 0;
  find('[data-action="more"]').hidden = items.length >= total;
}

function launchRow(launch) {
  const row = createElement("a", { className: "launch-row", attributes: { href: tokenPageUrl(launch.token) } }, [
    launchNameCell(launch),
    launchProgressCell(launch),
    stageElement(launch.graduated, "launch-stage"),
    launchPriceCell(launch),
  ]);
  return createElement("li", {}, [row]);
}

function launchNameCell({ name, symbol, creator }) {
  return createElement("span", { className: "launch-name" }, [
    createElement("span", { className: "launch-title" }, [
      createElement("strong", { text: name, attributes: { title: name } }),
      createElement("span", { className: "symbol", text: symbol }),
    ]),
    createElement("span", { className: "launch-creator", text: `by ${shortHex(creator)}` }),
  ]);
}

function launchProgressCell({ raisedWei, thresholdWei, graduated }) {
  const percent = curvePercent(raisedWei, thresholdWei, graduated);
  return createElement("span", { className: "launch-progress" }, [
    createElement("span", { className: "cell-label", text: "Raised of threshold" }),
    createElement("span", { className: "progress-figures" }, [
      createElement("span", { text: `${formatUnits(raisedWei)} / ${formatBnb(thresholdWei)}` }),
      createElement("span", { className: "unit", text: `${PERCENT_FORMAT.format(percent)}%` }),
    ]),
    progressBar(percent),
  ]);
}

function launchPriceCell({ priceWeiPerToken }) {
  return createElement("span", { className: "launch-price" }, [
    createElement("span", { className: "cell-label", text: "Price per token" }),
    `${formatUnits(priceWeiPerToken)} `,
    createElement("span", { className: "unit", text: "BNB" }),
  ]);
}

function curvePercent(raisedWei, thresholdWei, graduated) {
  return graduated ? 100 : progressPercent(raisedWei, thresholdWei);
}

function progressBar(percent) {
  const fill = createElement("span", { className: "bar-fill" });
  fill.style.width = `${percent}%`;
  return createElement("span", { className: "bar", attributes: { "aria-hidden": "true" } }, [fill]);
}

function stageElement(graduated, className) {
  const stage = createElement("span", { className });
  renderStage(stage, graduated);
  return stage;
}

function renderStage(node, graduated) {
  node.textContent = graduated ? "Graduated" : "On curve";
  node.classList.add("stage");
  node.classList.toggle("stage-graduated", graduated);
}

async function submitLaunch(form) {
  const launch = readLaunchForm(form);
  await ensureReady();
  // The curve is created in this same transaction, so no trade can come before the first buy.
  const minTokens = 0n;
  const values = [launch.name, launch.symbol, randomSalt(), minTokens];
  const data = encodeCall("launch(string,string,bytes32,uint256)", values);
  const receipt = await sendTransaction({ to: state.config.factory, data, value: launch.firstBuyWei }, "Launch");
  const token = launchedToken(receipt);
  showNotice(`Launched ${launch.symbol}. Opening its page…`);
  location.assign(tokenPageUrl(token));
}

function readLaunchForm(form) {
  const name = fieldValue(form, "name");
  const symbol = fieldValue(form, "symbol");
  const firstBuy = fieldValue(form, "firstBuy");
  requireByteLength("name", name, NAME_MAX_BYTES);
  requireByteLength("symbol", symbol, SYMBOL_MAX_BYTES);
  return { name, symbol, firstBuyWei: firstBuy ? parseAmount(firstBuy) : 0n };
}

function requireByteLength(field, text, maxBytes) {
  const length = UTF8.encode(text).length;
  if (length === 0) throw new UserError(`Give the token a ${field}.`);
  if (length > maxBytes) throw new UserError(`The ${field} is ${length} bytes long; the limit is ${maxBytes}.`);
}

function launchedToken(receipt) {
  const factory = requireConfig().factory;
  const log = (receipt.logs ?? []).find(
    (entry) => entry.address?.toLowerCase() === factory && entry.topics?.[0]?.toLowerCase() === LAUNCHED_TOPIC,
  );
  if (!log?.topics?.[1]) {
    throw new UserError("Launched, but the receipt doesn't name the token. It appears in the list shortly.");
  }
  return parseAddress(`0x${log.topics[1].slice(-ADDRESS_HEX_DIGITS)}`);
}

function tokenAddressFromUrl() {
  const address = new URLSearchParams(location.search).get("address");
  return address && ADDRESS_PATTERN.test(address) ? address.toLowerCase() : null;
}

function bindTokenPage() {
  restoreSlippage();
  bindSlippage();
  bindTradeForm("buy", submitBuy);
  bindTradeForm("sell", submitSell);
  bindClick("max", fillMaximum);
  bindClick("copy", copyTokenAddress);
}

function beginTokenPage() {
  state.tokenAddress = tokenAddressFromUrl();
  if (!state.tokenAddress) {
    setText("token-status", "This link doesn't name a token. Pick one from the list of launches.");
    return;
  }
  setText("address", state.tokenAddress);
  pollEvery(refreshToken, TOKEN_POLL_MS, "token-status");
}

async function refreshToken() {
  const raw = await fetchTokenDetail(state.tokenAddress);
  const token = parseTokenDetail(raw);
  if (changedSinceLastRender("token", raw)) {
    state.token = token;
    renderToken(token);
    refreshQuotes();
  }
  await refreshHoldings();
}

function refreshQuotes() {
  for (const kind of TRADE_KINDS) {
    if (amountText(kind)) previewQuote(kind);
  }
}

async function fetchTokenDetail(address) {
  try {
    return await fetchJson(`/api/token/${address}`);
  } catch (error) {
    if (!(error instanceof ApiError) || error.status !== HTTP_NOT_FOUND) throw error;
    throw new UserError("The server hasn't seen a launch at this address yet. A new launch fills in by itself.");
  }
}

function renderToken(token) {
  document.title = `${token.name} (${token.symbol}) · Ratelix`;
  renderTokenHead(token);
  renderCurve(token);
  renderTradeAvailability(token);
  renderPromises(token.promises);
  renderTrades(token.trades);
  renderLinks(token);
  renderHoldings();
}

function renderTokenHead({ name, symbol, graduated }) {
  setText("name", name);
  setText("symbol", symbol);
  setText("sell-unit", symbol);
  renderStage(bound("stage"), graduated);
}

function renderCurve(token) {
  const percent = curvePercent(token.raisedWei, token.thresholdWei, token.graduated);
  const remainingWei = token.thresholdWei > token.raisedWei ? token.thresholdWei - token.raisedWei : 0n;
  setText("progress", token.graduated ? "Graduated" : `${PERCENT_FORMAT.format(percent)}% to graduation`);
  setText("raise-line", `${formatUnits(token.raisedWei)} of ${formatBnb(token.thresholdWei)}`);
  setText("remaining", formatBnb(remainingWei));
  bound("raise-bar").style.width = `${percent}%`;
  const figures = {
    price: formatBnb(token.priceWeiPerToken),
    raised: formatBnb(token.raisedWei),
    threshold: formatBnb(token.thresholdWei),
    supply: formatTokens(token.supply, token.symbol),
    "reserve-wei": formatBnb(token.reservesWei),
    "reserve-tokens": formatTokens(token.reservesTokens, token.symbol),
    "launched-block": INTEGER_FORMAT.format(token.launchedBlock),
    creator: shortHex(token.creator),
  };
  for (const [name, text] of Object.entries(figures)) setText(name, text);
}

function renderTradeAvailability({ graduated }) {
  const closed = bound("trade-closed");
  closed.hidden = !graduated;
  closed.textContent = graduated
    ? "This curve has graduated and no longer buys or sells. The token trades in its PancakeSwap V2 pair."
    : "";
  for (const kind of TRADE_KINDS) tradeForm(kind).hidden = graduated;
}

function renderPromises(promises) {
  const proved = promises.filter((promise) => promise.status === PROVED).length;
  setText("proof-count", `${proved} of ${promises.length} proved`);
  bound("promises").replaceChildren(...promises.map(promiseRow));
  bound("promises-empty").hidden = promises.length > 0;
}

function promiseRow({ id, sentence, status }) {
  const statusClass = status === PROVED ? "status-proved" : "status-stated";
  return createElement("li", { className: "promise", attributes: { title: id } }, [
    createElement("span", { className: "promise-sentence", text: sentence }),
    createElement("span", { className: `promise-status ${statusClass}`, text: status }),
  ]);
}

function renderTrades(trades) {
  bound("trades").replaceChildren(...trades.map(tradeRow));
  bound("trades-empty").hidden = trades.length > 0;
}

function tradeRow({ kind, trader, wei, tokens, block, tx }) {
  return createElement("tr", {}, [
    createElement("td", { className: `col-side side-${kind}`, text: kind === "buy" ? "Buy" : "Sell" }),
    createElement("td", { text: formatUnits(wei) }),
    createElement("td", { text: formatUnits(tokens) }),
    createElement("td", { className: "col-trader" }, [createLink(explorerUrl("address", trader), shortHex(trader))]),
    createElement("td", { className: "col-block", text: INTEGER_FORMAT.format(block) }),
    createElement("td", {}, [createLink(explorerUrl("tx", tx), shortHex(tx))]),
  ]);
}

function renderLinks(token) {
  const entries = [
    ["Token", explorerUrl("token", token.token), token.token],
    ["Curve", explorerUrl("address", token.curve), token.curve],
    ["Creator", explorerUrl("address", token.creator), token.creator],
    ["Pair", token.pair && explorerUrl("address", token.pair), token.pair],
    ["Factory", explorerUrl("address", state.config.factory), state.config.factory],
  ];
  bound("links").replaceChildren(...entries.filter(([, href]) => href).map(linkRow));
}

function linkRow([label, href, address]) {
  const link = createLink(href, [
    createElement("span", { className: "link-label", text: label }),
    createElement("span", { className: "link-value", text: address }),
  ]);
  return createElement("li", {}, [link]);
}

async function copyTokenAddress() {
  if (!state.tokenAddress) throw new UserError("This page names no token to copy.");
  if (!navigator.clipboard) throw new UserError("This browser can't copy from here. Select the address instead.");
  await navigator.clipboard.writeText(state.tokenAddress);
  showNotice("Address copied.");
}

function requireToken() {
  if (!state.token) throw new UserError("This token hasn't loaded yet. Wait a moment, then try again.");
  return state.token;
}

async function refreshHoldings() {
  if (!state.token || !state.account || !onRightChain()) {
    state.holdings = null;
    renderHoldings();
    return;
  }
  try {
    state.holdings = await readHoldings(state.token.token, state.account);
    renderHoldings();
  } catch (error) {
    state.holdings = null;
    setText("holdings", `Balance not read: ${plainMessage(error)}`);
  }
}

async function readHoldings(token, account) {
  const [tokens, balance] = await Promise.all([
    readUint(token, encodeCall("balanceOf(address)", [account])),
    walletRequest("eth_getBalance", [account, "latest"]),
  ]);
  return { tokens, wei: BigInt(balance) };
}

function renderHoldings() {
  setText("holdings", holdingsText());
}

function holdingsText() {
  const { account, holdings, token } = state;
  if (!account) return "Connect a wallet to trade";
  if (!onRightChain()) return "Switch network to trade";
  if (!holdings || !token) return NOT_READ;
  return `You hold ${formatTokens(holdings.tokens, token.symbol)} · ${formatBnb(holdings.wei)}`;
}

function slippageChoices() {
  return [...document.querySelectorAll('input[name="slippage"]')];
}

function restoreSlippage() {
  const saved = Number(readStoredSlippage());
  const choice = slippageChoices().find((input) => Number(input.value) === saved);
  if (!choice) return;
  choice.checked = true;
  state.slippageBps = saved;
}

function readStoredSlippage() {
  try {
    return localStorage.getItem(SLIPPAGE_STORAGE_KEY);
  } catch {
    // Browsers may block storage; the default then stands.
    return null;
  }
}

function storeSlippage(bps) {
  try {
    localStorage.setItem(SLIPPAGE_STORAGE_KEY, String(bps));
  } catch {
    // Browsers may block storage; the choice then lasts for this page only.
  }
}

function bindSlippage() {
  for (const input of slippageChoices()) {
    input.addEventListener("change", () => chooseSlippage(Number(input.value)));
  }
}

function chooseSlippage(bps) {
  state.slippageBps = bps;
  storeSlippage(bps);
  for (const kind of TRADE_KINDS) renderQuote(kind);
}

function withSlippage(amount) {
  return (amount * (BASIS_POINTS - BigInt(state.slippageBps))) / BASIS_POINTS;
}

function tradeForm(kind) {
  return find(`[data-form="${kind}"]`);
}

function amountText(kind) {
  return fieldValue(tradeForm(kind), "amount");
}

function bindTradeForm(kind, submit) {
  const form = tradeForm(kind);
  let timer = 0;
  form.elements.namedItem("amount").addEventListener("input", () => {
    clearTimeout(timer);
    timer = setTimeout(() => previewQuote(kind), QUOTE_DELAY_MS);
  });
  bindSubmit(form, submit);
}

async function fetchQuote(kind, amount) {
  const { parameter, field } = QUOTES[kind];
  const reply = await fetchJson(`/api/quote/${requireToken().curve}?${parameter}=${amount}`);
  return parseBaseUnits(reply[field]);
}

async function previewQuote(kind) {
  const request = ++state.quoteRequests[kind];
  const { quote, error } = await quoteOrError(kind);
  if (request !== state.quoteRequests[kind]) return;
  state.quotes[kind] = quote;
  renderQuote(kind, error);
}

async function quoteOrError(kind) {
  const text = amountText(kind);
  if (!text) return { quote: null, error: null };
  try {
    return { quote: await fetchQuote(kind, parseAmount(text)), error: null };
  } catch (error) {
    return { quote: null, error };
  }
}

function renderQuote(kind, error = null) {
  const quote = state.quotes[kind];
  const expected = bound(`${kind}-quote`);
  expected.textContent = error ? plainMessage(error) : formatQuote(kind, quote);
  expected.title = expected.textContent;
  setText(`${kind}-minimum`, quote === null ? NOT_READ : formatQuote(kind, withSlippage(quote)));
}

function formatQuote(kind, amount) {
  return amount === null ? NOT_READ : QUOTES[kind].format(amount);
}

async function submitBuy() {
  const token = requireToken();
  const paidWei = requirePositive(parseAmount(amountText("buy")));
  await ensureReady();
  const minTokens = withSlippage(await fetchQuote("buy", paidWei));
  const data = encodeCall("buy(uint256)", [minTokens]);
  const receipt = await sendTransaction({ to: token.curve, data, value: paidWei }, "Buy");
  await finishTrade("buy", `Bought with ${formatBnb(paidWei)}. ${TRADE_SHOWS_LATER}`, receipt);
}

async function submitSell() {
  const token = requireToken();
  const tokens = requirePositive(parseAmount(amountText("sell")));
  await ensureReady();
  await requireHeld(tokens);
  await ensureAllowance(token, tokens);
  const minWei = withSlippage(await fetchQuote("sell", tokens));
  const data = encodeCall("sell(uint256,uint256)", [tokens, minWei]);
  const receipt = await sendTransaction({ to: token.curve, data }, "Sell");
  const sold = formatTokens(tokens, token.symbol);
  await finishTrade("sell", `Sold ${sold} for at least ${formatBnb(minWei)}. ${TRADE_SHOWS_LATER}`, receipt);
}

async function requireHeld(tokens) {
  await refreshHoldings();
  if (!state.holdings) throw new UserError(BALANCE_NOT_READ);
  if (tokens > state.holdings.tokens) {
    const held = formatTokens(state.holdings.tokens, state.token.symbol);
    throw new UserError(`You hold ${held}, less than you want to sell.`);
  }
}

async function ensureAllowance(token, tokens) {
  const data = encodeCall("allowance(address,address)", [state.account, token.curve]);
  if ((await readUint(token.token, data)) >= tokens) return;
  // Approve only what this sale takes, so the curve keeps no standing allowance.
  const approval = encodeCall("approve(address,uint256)", [token.curve, tokens]);
  await sendTransaction({ to: token.token, data: approval }, "Step 1 of 2, let the curve take these tokens");
}

async function finishTrade(kind, message, receipt) {
  tradeForm(kind).reset();
  state.quoteRequests[kind] += 1;
  state.quotes[kind] = null;
  renderQuote(kind);
  showNotice(message, { link: transactionLink(receipt.transactionHash) });
  await refreshHoldings();
}

async function fillMaximum() {
  await ensureReady();
  await refreshHoldings();
  if (!state.holdings) throw new UserError(BALANCE_NOT_READ);
  tradeForm("sell").elements.namedItem("amount").value = toDecimalText(state.holdings.tokens);
  await previewQuote("sell");
}

const PAGES = {
  launches: { bind: bindLaunchesPage, begin: beginLaunchesPage },
  token: { bind: bindTokenPage, begin: beginTokenPage },
};

async function start() {
  const page = PAGES[document.body.dataset.page];
  bindClick("connect", connectFromButton);
  page.bind();
  try {
    await loadConfig();
    await restoreWallet().catch(showError);
    page.begin();
  } catch (error) {
    showError(error);
  }
}

start();
