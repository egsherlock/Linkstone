/** The radio's ring and dot, level with the account's title. */
export function RadioMark({ selected }: { selected: boolean }) {
  return (
    <span
      aria-hidden="true"
      className={`mt-0.5 flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded-full border-[1.5px] transition-colors duration-150 ${
        selected ? 'border-accent' : 'border-ink-3 group-hover:border-ink-2'
      }`}
    >
      <span className={`h-2 w-2 rounded-full bg-accent transition-[opacity,transform] duration-200 ${selected ? 'scale-100 opacity-100' : 'scale-50 opacity-0'}`} />
    </span>
  );
}
