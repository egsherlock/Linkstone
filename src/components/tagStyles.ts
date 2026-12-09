import type { VersionTag } from '../logic/versions';

/** One colour per test-version word, the same everywhere (DESIGN.md). */
export const tagClass: Record<VersionTag, { flag: string; chip: string }> = {
  PTR: { flag: 'bg-tag-ptr text-[#1f1405]', chip: 'text-tag-ptr border-tag-ptr/45 bg-tag-ptr/12' },
  BETA: { flag: 'bg-tag-beta text-[#06142b]', chip: 'text-tag-beta border-tag-beta/45 bg-tag-beta/12' },
  ALPHA: { flag: 'bg-tag-alpha text-[#190a33]', chip: 'text-tag-alpha border-tag-alpha/45 bg-tag-alpha/12' },
  TEST: { flag: 'bg-tag-test text-[#04201e]', chip: 'text-tag-test border-tag-test/45 bg-tag-test/12' },
};
