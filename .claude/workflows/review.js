export const meta = {
  name: 'review',
  description: 'Review a branch of Curricle from three sides, then verify every finding in one pass. args: { base }',
  phases: [{ title: 'Find' }, { title: 'Verify' }],
}

const base = (args && args.base) || 'origin/main'
const LIST = {
  type: 'object',
  required: ['findings'],
  properties: {
    findings: {
      type: 'array',
      items: { type: 'object', required: ['where', 'problem'], properties: { where: { type: 'string' }, problem: { type: 'string' }, input: { type: 'string' } } },
    },
  },
}
const VERDICTS = {
  type: 'object',
  required: ['verdicts'],
  properties: {
    verdicts: {
      type: 'array',
      items: { type: 'object', required: ['index', 'real', 'why'], properties: { index: { type: 'integer' }, real: { type: 'boolean' }, why: { type: 'string' } } },
    },
  },
}

phase('Find')
const sides = [
  ['security-reviewer', 'Look for harm to the person.'],
  ['evidence-adversary', 'Look for a way to print a claim without evidence.'],
  ['docs-verifier', 'Look for documents that no longer say what the program does.'],
]
const found = await parallel(
  sides.map(([role, task]) => () => agent(`${task} Review the changes of this branch against ${base}: git diff ${base}...HEAD.`, { agentType: role, label: role, schema: LIST })),
)
if (found.some((r) => !r)) log('A reviewer did not finish: its side is not covered.')
const findings = found.filter(Boolean).flatMap((r) => r.findings)
if (!findings.length) return []

phase('Verify')
const checked = await agent(
  `Try to refute each finding on the code of this branch. Reproduce it when you can. A finding that you cannot reproduce or explain with the code is not real.\n${JSON.stringify(findings.map((f, index) => ({ index, ...f })))}`,
  { label: 'verify', schema: VERDICTS },
)
// A finding without a verdict stays open: silence is not a refutation.
return findings.map((f, i) => ({ ...f, verdict: checked?.verdicts.find((v) => v.index === i) ?? 'not verified' }))
