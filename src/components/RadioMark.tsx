/** The radio's ring and dot, level with the first line beside it (POLISH 4.5). An empty ring when not chosen, everywhere. */
export function RadioMark({ selected }: { selected: boolean }) {
  return (
    <span
      aria-hidden="true"
      className={`mt-0.5 flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded-full border-[1.5px] transition-colors duration-[var(--dur-fast)] ${
        selected ? 'border-accent' : 'border-ink-3 group-hover:border-ink-2'
      }`}
    >
      <span className={`radio-dot h-2 w-2 rounded-full bg-accent transition-[opacity,transform] duration-200 ${selected ? 'scale-100 opacity-100' : 'scale-50 opacity-0'}`} />
    </span>
  );
}
