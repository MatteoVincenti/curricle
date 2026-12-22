export const meta = {
  name: 'feature',
  description: 'Design, implement and review one change of Curricle. args: { goal, crate, files }',
  whenToUse: 'A change in one crate that is worth two independent reviews.',
  phases: [{ title: 'Implement' }, { title: 'Review' }, { title: 'Correct' }],
}

const { goal, crate, files } = args
const FINDINGS = {
  type: 'object',
  required: ['findings'],
  properties: {
    findings: {
      type: 'array',
      items: {
        type: 'object',
        required: ['where', 'problem', 'severity', 'tried'],
        properties: {
          where: { type: 'string' },
          problem: { type: 'string' },
          severity: { enum: ['high', 'medium', 'low'] },
          tried: { type: 'boolean', description: 'true when you saw it happen' },
        },
      },
    },
  },
}

phase('Implement')
const report = await agent(`Goal: ${goal}\nCrate: ${crate}\nStart from: ${files}`, { agentType: 'rust-implementer', label: `implement:${crate}` })

phase('Review')
const reviews = await parallel(
  ['security-reviewer', 'evidence-adversary'].map((role) => () =>
    agent(`Review the uncommitted changes in crates/${crate} (git diff, git status). The goal was: ${goal}. Do not trust any description of the change: read it and try it.`, { agentType: role, label: role, schema: FINDINGS }),
  ),
)
const findings = reviews.filter(Boolean).flatMap((r) => r.findings).filter((f) => f.severity !== 'low' || f.tried)
if (reviews.some((r) => !r)) log('A reviewer did not finish: its part is not covered.')
if (!findings.length) return { report, findings }

phase('Correct')
const corrected = await agent(
  `Goal: ${goal}\nCrate: ${crate}\nTwo reviewers reported these problems. Reproduce each one with a test, then correct it. If one is wrong, say why instead.\n${JSON.stringify(findings)}`,
  { agentType: 'rust-implementer', label: 'correct' },
)
return { report, findings, corrected }
