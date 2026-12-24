# Parser

The parser follows each chain's new blocks and publishes their transactions to the consumers. Each chain has a row in `parser_state`, read on every loop, so a change applies without a restart.

## Settings

| Column | Effect |
| --- | --- |
| `is_enabled` | Parses the chain. A disabled chain resumes where it stopped. |
| `block_time` | Average milliseconds between blocks. Sets when to look for the next block. |
| `await_blocks` | Stays this many blocks behind the tip. |
| `parallel_blocks` | Blocks fetched together in one batch. Speeds up catch-up without adding requests. |
| `queue_behind_blocks` | More than this many blocks behind, blocks go to the queue instead of being parsed inline. |
| `timeout_between_blocks` | Pause in milliseconds after each batch, for nodes that rate-limit. On a chain with fast blocks, more of them share the next batch. |
| `timeout_latest_block` | Shortest gap in milliseconds between checks for a new block. 0 lets `block_time` decide. |

## Checking for a new block

The next block is due `block_time` after the parser first saw the latest one. Until then the parser waits, at most `parserMaxCheckInterval` (8 s) at a time. Once the block is late, it checks every `parserMinCheckInterval` (1 s). No wait is shorter than `timeout_latest_block`.

```mermaid
flowchart TD
    Check{"New block?"} -->|Yes| Parse["Parse it"]
    Parse --> Check
    Check -->|No, not due yet| Due["Wait until due, up to 8 s"]
    Check -->|No, late| Late["Wait 1 s"]
    Due --> Floor["Wait at least timeout_latest_block"]
    Late --> Floor
    Floor --> Check
```

## Slowing a chain down

Set `timeout_latest_block` for a chain that doesn't need its transactions within seconds, or whose blocks come at random times, such as Bitcoin or Cardano: a late block there can be minutes away, and checking it every second wastes requests. A 20 s chain with a block 14 s late:

```mermaid
gantt
    dateFormat ss
    axisFormat %S s
    section Default
    Wait until due : 00, 20
    Late, check every 1 s : crit, 20, 34
    Block : milestone, 34, 0s
    section 10 s minimum
    Check every 10 s : 00, 40
    Block : milestone, 34, 0s
```

The default finds the block at 34 s after 17 checks. With the 10 s minimum it takes 4 checks and finds the block at 40 s.

## Batches

The parser fetches the blocks of a batch at once and publishes the batch when every block is back. How many requests that takes depends on the chain:

| Chain | Requests per batch |
| --- | --- |
| EVM | One for the blocks, one for the receipts of those with transactions |
| Aptos | The first and last block, then the transactions between them in pages |
| Others | One or more per block |

`parallel_blocks` stays within what the chain's nodes accept in one request.

Where each block is its own request, the slowest one sets the batch's time. A batch of 3 where one block hangs on its first node:

```mermaid
gantt
    dateFormat ss
    axisFormat %S s
    section Block 101
    First node : 00, 01
    section Block 102
    First node : 00, 01
    section Block 103
    No answer until request.timeout : crit, 00, 15
    Next node : 15, 16
    section Batch
    Published : milestone, 16, 0s
```

A chain keeps up only while `parallel_blocks` divided by the batch's time stays above its block rate.

## Failures

- Dynode retries a failed block request on its next node before the parser sees it, so a failure here means every attempt failed. A slow block that answers is not a failure; it is sent to the next node only when the chain sets `request.backup` ([Dynode backup requests](DYNODE.md#backup-requests)).
- A block the node reports but doesn't serve yet is retried after the shortest wait, and logged as info.
- Any other failure is retried after the full wait for the next block, and logged as an error. Blocks of the batch that already succeeded are kept, so the retry fetches only the failed ones.
- A queued block whose fetch fails goes back on the queue until it succeeds.
