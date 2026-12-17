import type { KeyDef } from "./api";
import { slot } from "./api";

const U = 56; // pixels per key unit
const GAP = 4;

interface Props {
  keys: KeyDef[];
  fill?: (slot: number) => string | undefined;
  label?: (k: KeyDef) => string;
  selected?: Set<number>;
  onKey?: (slot: number, e: React.MouseEvent) => void;
}

/** The keyboard drawn from the device file, so any layout can be shown. */
export function Keyboard({ keys, fill, label, selected, onKey }: Props) {
  const w = Math.max(...keys.map((k) => k.x + k.w));
  const h = Math.max(...keys.map((k) => k.y)) + 1;
  return (
    <svg className="kb" viewBox={`${-GAP} ${-GAP} ${w * U + GAP} ${h * U + GAP}`} role="group">
      {keys.map((k) => {
        const s = slot(k);
        const sel = selected?.has(s);
        const f = fill?.(s);
        const text = label ? label(k) : k.label;
        return (
          <g
            key={k.index}
            className={"key" + (sel ? " sel" : "") + (onKey ? " click" : "")}
            transform={`translate(${k.x * U} ${k.y * U})`}
            onClick={(e) => onKey?.(s, e)}
          >
            <title>{k.label}</title>
            <rect width={k.w * U - GAP} height={U - GAP} rx={10} />
            {f && <rect className="glow" x={5} y={U - GAP - 11} width={k.w * U - GAP - 10} height={5} rx={2.5} fill={f} />}
            <text x={(k.w * U - GAP) / 2} y={(U - GAP) / 2 - 2} fontSize={text.length > 6 ? 10 : 13}>
              {text}
            </text>
          </g>
        );
      })}
    </svg>
  );
}
