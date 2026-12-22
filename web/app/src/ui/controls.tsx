// The dashboard's own controls, drawn with the design's tokens so that they follow the desktop's
// theme and VS Code's alike.

import {
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useEffectEvent,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { Check, ChevronDown, Search } from "./icons";

/** Text for screen readers only. */
export function Hidden({ children }: { children: ReactNode }) {
  return <span className="visually-hidden">{children}</span>;
}

export interface Choice<T> {
  value: T;
  label: string;
  /** Opens a dialog that asks for more, so choosing it again counts. */
  asks?: boolean;
}

/** How close to the page's edge a menu may come. */
const EDGE = 8;

/** Keeps a menu within the page, wherever its button is. */
export function keepInPage(menu: HTMLElement | null): void {
  if (!menu) return;
  menu.style.translate = "";
  const { left, right } = menu.getBoundingClientRect();
  const over = right - (document.documentElement.clientWidth - EDGE);
  const by = Math.max(EDGE - left, Math.min(0, -over));
  if (by !== 0 && (left < EDGE || over > 0)) menu.style.translate = `${String(by)}px`;
}

/** A row of buttons of which one is pressed, such as the date range. */
export function Segmented<T extends string>({
  label,
  value,
  choices,
  onChange,
}: {
  label: string;
  /** The choice pressed, or a value that is none of them. */
  value: NoInfer<T> | null;
  choices: readonly Choice<T>[];
  onChange: (value: T) => void;
}) {
  return (
    <div role="group" aria-label={label} className="segmented">
      {choices.map((choice) => (
        <button
          key={choice.value}
          type="button"
          aria-pressed={choice.value === value}
          onClick={() => {
            onChange(choice.value);
          }}
        >
          {choice.label}
        </button>
      ))}
    </div>
  );
}

/** A button that opens a menu of choices, of which one is checked: a filter. */
export function Picker<T>({
  label,
  value,
  choices,
  onChange,
  text,
  active = false,
}: {
  /** What the choice is of, such as `Model`. */
  label: string;
  /** The choice checked, or a value that is none of them. */
  value: T;
  choices: readonly Choice<T>[];
  onChange: (value: T) => void;
  /** What the button says, where that is not the checked choice's label. */
  text?: string | undefined;
  /** Draws the button as chosen, beside others of which one is. */
  active?: boolean;
}) {
  const [open, setOpen] = useState<"first" | "last" | "checked" | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const menuId = useId();
  const checked = choices.findIndex((choice) => Object.is(choice.value, value));
  const says = text ?? choices[checked]?.label ?? label;

  const items = () => [
    ...(menu.current?.querySelectorAll<HTMLElement>("[role=menuitemradio]") ?? []),
  ];

  useLayoutEffect(() => {
    if (open === null) return;
    keepInPage(menu.current);
    const all = items();
    const target =
      open === "first" ? all[0] : open === "last" ? all.at(-1) : all[Math.max(0, checked)];
    target?.focus();
    target?.scrollIntoView({ block: "nearest" });
  }, [open, checked]);

  useEffect(() => {
    if (open === null) return;
    const close = (event: PointerEvent) => {
      const target = event.target as Node;
      if (!menu.current?.contains(target) && !button.current?.contains(target)) setOpen(null);
    };
    document.addEventListener("pointerdown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
    };
  }, [open]);

  const choose = (choice: Choice<T>) => {
    setOpen(null);
    button.current?.focus();
    if (choice.asks || !Object.is(choice.value, value)) onChange(choice.value);
  };

  const onButtonKey = (event: KeyboardEvent) => {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setOpen("checked");
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setOpen("last");
    }
  };

  const onMenuKey = (event: KeyboardEvent) => {
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLElement);
    const focus = (index: number) => all[(index + all.length) % all.length]?.focus();
    switch (event.key) {
      case "ArrowDown":
        focus(at + 1);
        break;
      case "ArrowUp":
        focus(at - 1);
        break;
      case "Home":
        focus(0);
        break;
      case "End":
        focus(all.length - 1);
        break;
      case "Escape":
        setOpen(null);
        button.current?.focus();
        break;
      case "Tab":
        setOpen(null);
        return;
      default: {
        if (event.key.length !== 1) return;
        const typed = event.key.toLowerCase();
        const next = [...all.slice(at + 1), ...all.slice(0, at + 1)].find((item) =>
          item.textContent.trim().toLowerCase().startsWith(typed),
        );
        next?.focus();
      }
    }
    event.preventDefault();
  };

  return (
    <div className="picker">
      <button
        ref={button}
        type="button"
        className={active ? "button chosen" : "button"}
        aria-haspopup="menu"
        aria-expanded={open !== null}
        aria-controls={open === null ? undefined : menuId}
        onClick={() => {
          setOpen(open === null ? "checked" : null);
        }}
        onKeyDown={onButtonKey}
      >
        {says !== label && <Hidden>{label}: </Hidden>}
        <span>{says}</span>
        <ChevronDown />
      </button>
      {open !== null && (
        <div
          ref={menu}
          id={menuId}
          role="menu"
          aria-label={label}
          className="menu"
          onKeyDown={onMenuKey}
        >
          {choices.map((choice, index) => (
            <button
              key={choice.label}
              type="button"
              role="menuitemradio"
              aria-checked={index === checked}
              aria-haspopup={choice.asks ? "dialog" : undefined}
              tabIndex={-1}
              onClick={() => {
                choose(choice);
              }}
            >
              <span className="check">{index === checked && <Check />}</span>
              {choice.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

/** A choice that is found by what it is called, or by its folder. */
export interface Found<T> extends Choice<T> {
  id: string;
  /** The folder it is in, shown under its name. */
  folder?: string | undefined;
}

/** A button that opens a list to search and choose one from, for a filter with too many choices
 * for a menu: the combobox of the ARIA Authoring Practices Guide, whose list follows the keys
 * while the focus stays in the search box. */
export function SearchPicker<T>({
  label,
  placeholder,
  none,
  value,
  all,
  choices,
  finds,
  onChange,
}: {
  /** What the choice is of, such as `Project`. */
  label: string;
  placeholder: string;
  /** What the list says when nothing is found, such as `No project matches.` */
  none: string;
  value: T;
  /** The choice of every one, first while nothing is searched for. */
  all: Found<T>;
  choices: readonly Found<T>[];
  finds: (search: string, choice: Found<T>) => boolean;
  onChange: (value: T) => void;
}) {
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState("");
  const [at, setAt] = useState(0);
  const button = useRef<HTMLButtonElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const id = useId();
  const searching = search.trim() !== "";
  const shown = searching ? choices.filter((choice) => finds(search, choice)) : [all, ...choices];
  const current = choices.find((choice) => Object.is(choice.value, value));

  useLayoutEffect(() => {
    if (open) field.current?.focus();
  }, [open]);

  // The button moves as the filters beside it appear.
  useLayoutEffect(() => {
    if (open) keepInPage(popup.current);
  });

  useLayoutEffect(() => {
    if (open) list.current?.children[at]?.scrollIntoView({ block: "nearest" });
  }, [open, at, search]);

  useEffect(() => {
    if (!open) return;
    const close = (event: PointerEvent) => {
      const target = event.target as Node;
      if (!popup.current?.contains(target) && !button.current?.contains(target)) setOpen(false);
    };
    document.addEventListener("pointerdown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
    };
  }, [open]);

  const show = () => {
    setSearch("");
    setAt(
      Math.max(
        0,
        [all, ...choices].findIndex((choice) => Object.is(choice.value, value)),
      ),
    );
    setOpen(true);
  };

  const leave = () => {
    setOpen(false);
    button.current?.focus();
  };

  const choose = (choice: Found<T> | undefined) => {
    if (!choice) return;
    leave();
    if (!Object.is(choice.value, value)) onChange(choice.value);
  };

  const onKey = (event: KeyboardEvent) => {
    const last = shown.length - 1;
    switch (event.key) {
      case "ArrowDown":
        setAt(at >= last ? 0 : at + 1);
        break;
      case "ArrowUp":
        setAt(at <= 0 ? Math.max(0, last) : at - 1);
        break;
      case "PageDown":
        setAt(Math.max(0, Math.min(last, at + 8)));
        break;
      case "PageUp":
        setAt(Math.max(0, at - 8));
        break;
      case "Enter":
        choose(shown[at]);
        break;
      case "Escape":
        leave();
        break;
      case "Tab":
        setOpen(false);
        return;
      default:
        return;
    }
    event.preventDefault();
  };

  return (
    <div className="picker">
      <button
        ref={button}
        type="button"
        className="button"
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? `${id}-popup` : undefined}
        onClick={() => {
          if (open) setOpen(false);
          else show();
        }}
        onKeyDown={(event) => {
          if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
          event.preventDefault();
          show();
        }}
      >
        <Hidden>{label}: </Hidden>
        <span className={current ? "mono picked" : undefined}>{current?.label ?? all.label}</span>
        <ChevronDown />
      </button>
      {open && (
        <div
          ref={popup}
          id={`${id}-popup`}
          role="dialog"
          aria-label={label}
          className="menu search-menu"
        >
          <label className="search">
            <Search />
            <Hidden>{placeholder}</Hidden>
            <input
              ref={field}
              type="text"
              role="combobox"
              aria-expanded="true"
              aria-controls={`${id}-list`}
              aria-autocomplete="list"
              aria-activedescendant={shown[at] ? `${id}-${String(at)}` : undefined}
              autoComplete="off"
              spellCheck={false}
              placeholder={placeholder}
              value={search}
              onChange={(event) => {
                setSearch(event.target.value);
                setAt(0);
              }}
              onKeyDown={onKey}
            />
          </label>
          <ul ref={list} id={`${id}-list`} role="listbox" aria-label={label}>
            {shown.map((choice, index) => {
              const chosen = Object.is(choice.value, value);
              return (
                <li
                  key={choice.id}
                  id={`${id}-${String(index)}`}
                  role="option"
                  aria-selected={chosen}
                  className={index === at ? "at" : undefined}
                  onPointerDown={(event) => {
                    // The focus stays in the search box.
                    event.preventDefault();
                  }}
                  onClick={() => {
                    choose(choice);
                  }}
                >
                  <span className="check">{chosen && <Check />}</span>
                  <span className="found">
                    <span className={choice === all ? undefined : "mono"}>{choice.label}</span>
                    {choice.folder && <span className="mono found-folder">{choice.folder}</span>}
                  </span>
                </li>
              );
            })}
          </ul>
          <p role="status" className={shown.length === 0 ? "note none-found" : "visually-hidden"}>
            {shown.length === 0 ? none : searching ? `${String(shown.length)} found` : ""}
          </p>
        </div>
      )}
    </div>
  );
}

/** What a table is sorted by, and which way. */
export interface Order<F extends string> {
  by: F;
  ascending: boolean;
}

/** A column's heading that sorts its table: the largest first, or for names the first in the
 * alphabet, and the other way round when it is chosen again. */
export function SortHeading<F extends string>({
  figure,
  order,
  names = false,
  className,
  onSort,
  children,
}: {
  figure: F;
  order: Order<F>;
  /** The column holds names rather than figures. */
  names?: boolean;
  className?: string;
  onSort: (order: Order<F>) => void;
  children: ReactNode;
}) {
  const sorted = order.by === figure;
  const ascending = sorted ? order.ascending : names;
  return (
    <th
      scope="col"
      className={className}
      aria-sort={sorted ? (ascending ? "ascending" : "descending") : undefined}
    >
      <button
        type="button"
        className={ascending ? "sort up" : "sort"}
        onClick={() => {
          onSort({ by: figure, ascending: sorted ? !ascending : names });
        }}
      >
        {children}
        <ChevronDown size={12} stroke={2.25} />
      </button>
    </th>
  );
}

/** A search box that reports what is typed once typing pauses. */
export function SearchField({
  label,
  placeholder,
  value,
  onChange,
}: {
  label: string;
  placeholder: string;
  value: string;
  onChange: (value: string) => void;
}) {
  const [text, setText] = useState(value);
  const [given, setGiven] = useState(value);
  if (value !== given) {
    setGiven(value);
    setText(value);
  }
  const report = useEffectEvent((typed: string) => {
    onChange(typed);
  });
  useEffect(() => {
    if (text === value) return;
    const timer = setTimeout(() => {
      report(text);
    }, 250);
    return () => {
      clearTimeout(timer);
    };
  }, [text, value]);
  return (
    <label className="search">
      <Search />
      <Hidden>{label}</Hidden>
      <input
        type="search"
        placeholder={placeholder}
        value={text}
        onChange={(event) => {
          setText(event.target.value);
        }}
      />
    </label>
  );
}

/** An on and off setting. */
export function Switch({
  checked,
  onChange,
  labelledBy,
  describedBy,
  disabled = false,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  labelledBy: string;
  describedBy?: string;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="switch"
      className="switch"
      aria-checked={checked}
      aria-labelledby={labelledBy}
      aria-describedby={describedBy}
      disabled={disabled}
      onClick={() => {
        onChange(!checked);
      }}
    >
      <span className="switch-thumb" />
    </button>
  );
}
