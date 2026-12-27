import { forwardRef, useEffect, useImperativeHandle, useRef } from 'react';
import { Editor, Mark, Node, mergeAttributes } from '@tiptap/core';
import StarterKit from '@tiptap/starter-kit';
import { ListItem } from '@tiptap/extension-list';
import {
  TEX_PT,
  documentToMarkdown,
  logoDimensions,
  markdownToDocument,
  validSize,
} from '../lib/markdownBridge';
import type { LogoApiItem, TemplateApiItem } from '../lib/tauri';

export interface SelectionState {
  bold: boolean;
  fontSize: number | null;
  logoSize: number | null;
  isLogo: boolean;
  isLink: boolean;
  linkHref: string;
}

export interface PaperEditorHandle {
  toggleBold: () => void;
  setLink: (href: string | null) => void;
  setFontSize: (size: number | null) => void;
  insertLogo: (id: string, size?: number) => void;
  setLogoSize: (size: number) => void;
  insertBlock: (kind: 'section' | 'entry' | 'paragraph' | 'bullet') => void;
  undo: () => void;
  redo: () => void;
}

interface Props {
  source: string;
  logos: LogoApiItem[];
  template?: TemplateApiItem;
  onChange: (markdown: string) => void;
  onSelection: (sel: SelectionState) => void;
  onError: (message: string) => void;
}

const FlatListItem = ListItem.extend({
  content: 'paragraph',
  addKeyboardShortcuts() {
    return {
      Enter: () => this.editor.commands.splitListItem(this.name),
      'Mod-Shift-7': () => false,
      Tab: () => true,
      'Shift-Tab': () => true,
    };
  },
});

const FontSize = Mark.create({
  name: 'fontSize',
  addAttributes() {
    return { size: { default: 10.5 } };
  },
  parseHTML() {
    return [{ tag: 'span[data-font-size]' }];
  },
  renderHTML({ HTMLAttributes }) {
    const size = Number(HTMLAttributes.size || 10.5);
    return [
      'span',
      {
        'data-font-size': size,
        style: `font-size:${size * TEX_PT}px;line-height:${size * (13.8 / 10.5) * TEX_PT}px`,
      },
      0,
    ];
  },
});

const LinkMark = Mark.create({
  name: 'link',
  inclusive: false,
  addAttributes() {
    return { href: { default: null } };
  },
  parseHTML() {
    return [{ tag: 'a[href]' }];
  },
  renderHTML({ HTMLAttributes }) {
    return ['a', mergeAttributes(HTMLAttributes, { rel: 'noopener noreferrer', tabindex: '-1' }), 0];
  },
});

const EntryField = Node.create({
  name: 'entryField',
  content: 'inline*',
  defining: true,
  parseHTML() {
    return [{ tag: 'div[data-entry-field]' }];
  },
  renderHTML() {
    return ['div', { 'data-entry-field': '', class: 'resume-entry-field' }, 0];
  },
});

const Entry = Node.create({
  name: 'entry',
  group: 'block',
  content: 'entryField entryField entryField',
  defining: true,
  isolating: true,
  parseHTML() {
    return [{ tag: 'div[data-resume-entry]' }];
  },
  renderHTML() {
    return ['div', { 'data-resume-entry': '', class: 'resume-entry' }, 0];
  },
});

const AvatarNode = Node.create({
  name: 'avatar',
  group: 'block',
  atom: true,
  selectable: true,
  addAttributes() {
    return { src: { default: '' } };
  },
  parseHTML() {
    return [{ tag: 'div[data-avatar]' }];
  },
  renderHTML({ node }) {
    return [
      'div',
      { 'data-avatar': node.attrs.src, class: 'resume-avatar-preview' },
      ['span', {}, `[头像: ${String(node.attrs.src || '')}]`],
    ];
  },
});

export const TiptapPaperEditor = forwardRef<PaperEditorHandle, Props>(function TiptapPaperEditor(
  { source, logos, template, onChange, onSelection, onError },
  ref
) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const editorRef = useRef<Editor | null>(null);
  const lastEmittedRef = useRef<string>(source);
  const selectedLogoPosRef = useRef<number | null>(null);
  const logosMapRef = useRef<Map<string, LogoApiItem>>(new Map());
  logosMapRef.current = new Map(logos.map((l) => [l.id, l]));

  const onChangeRef = useRef(onChange);
  const onSelectionRef = useRef(onSelection);
  const onErrorRef = useRef(onError);
  onChangeRef.current = onChange;
  onSelectionRef.current = onSelection;
  onErrorRef.current = onError;

  useEffect(() => {
    const el = hostRef.current;
    if (!el) return;

    const LogoNode = Node.create({
      name: 'logo',
      group: 'inline',
      inline: true,
      atom: true,
      selectable: true,
      addAttributes() {
        return { id: { default: '' }, size: { default: 10.5 } };
      },
      renderHTML({ node }) {
        const id = String(node.attrs.id || '');
        const item = logosMapRef.current.get(id);
        const dims = logoDimensions(Number(node.attrs.size || 10.5), item?.aspect_ratio ?? 1);
        return [
          'img',
          {
            'data-logo': id,
            src: item?.data_url || '',
            alt: id,
            class: 'resume-logo',
            style: `width:${dims.width}px;height:${dims.height}px`,
          },
        ];
      },
    });

    const emitSelection = (ed: Editor) => {
      const sel = ed.state.selection as { node?: { type: { name: string }; attrs: Record<string, unknown> }; from: number };
      if (sel.node?.type.name === 'logo') {
        selectedLogoPosRef.current = sel.from;
      } else if (ed.view.hasFocus()) {
        selectedLogoPosRef.current = null;
      }
      const remembered =
        selectedLogoPosRef.current === null ? null : ed.state.doc.nodeAt(selectedLogoPosRef.current);
      const logoNode =
        sel.node?.type.name === 'logo'
          ? sel.node
          : remembered?.type.name === 'logo'
            ? remembered
            : null;
      const isLink = ed.isActive('link');
      onSelectionRef.current({
        bold: ed.isActive('bold'),
        fontSize: (ed.getAttributes('fontSize').size as number | undefined) ?? null,
        logoSize: (logoNode?.attrs.size as number | undefined) ?? null,
        isLogo: !!logoNode,
        isLink,
        linkHref: isLink ? String(ed.getAttributes('link').href || '') : '',
      });
    };

    let initialDoc;
    try {
      initialDoc = markdownToDocument(source);
    } catch (err) {
      onErrorRef.current(err instanceof Error ? err.message : String(err));
      return;
    }

    const editor = new Editor({
      element: el,
      extensions: [
        StarterKit.configure({
          heading: { levels: [1, 2] },
          blockquote: false,
          codeBlock: false,
          code: false,
          italic: false,
          strike: false,
          horizontalRule: false,
          hardBreak: false,
          orderedList: false,
          listItem: false,
        }),
        FlatListItem,
        FontSize,
        LinkMark,
        Entry,
        EntryField,
        LogoNode,
        AvatarNode,
      ],
      content: initialDoc,
      editorProps: {
        attributes: { class: 'resume-paper', spellcheck: 'false' },
        handleDOMEvents: {
          click(_view, event) {
            if ((event.target as HTMLElement | null)?.closest('a')) {
              event.preventDefault();
            }
            return false;
          },
        },
        handlePaste(_view, event) {
          const text = event.clipboardData?.getData('text/plain');
          if (text === undefined) {
            event.preventDefault();
            onErrorRef.current('剪贴板缺少纯文本内容');
            return true;
          }
          event.preventDefault();
          if (editor.isActive('entryField') && /[\r\n]/.test(text)) {
            onErrorRef.current('经历的机构、职位和日期字段仅支持单行文字');
            return true;
          }
          const nodes = text
            .split(/\r?\n/)
            .map((line) => ({
              type: 'paragraph',
              content: line ? [{ type: 'text', text: line }] : [],
            }));
          editor.commands.insertContent(nodes);
          return true;
        },
        handleKeyDown(view, event) {
          if (view.composing || event.isComposing || event.keyCode === 229) return false;
          if (event.key === 'Tab' && editor.isActive('bulletList')) {
            event.preventDefault();
            return true;
          }
          if (event.key === 'Enter' && editor.isActive('entry')) {
            event.preventDefault();
            const { $from } = view.state.selection;
            let d = $from.depth;
            while (d > 0 && $from.node(d).type.name !== 'entry') d--;
            if (d) {
              const end = $from.after(d);
              editor.chain().insertContentAt(end, { type: 'paragraph' }).setTextSelection(end + 1).run();
            }
            return true;
          }
          if (event.key === 'Enter' && event.shiftKey) {
            event.preventDefault();
            return true;
          }
          return false;
        },
      },
      onUpdate({ editor: ed }) {
        try {
          const md = documentToMarkdown(ed.getJSON());
          lastEmittedRef.current = md;
          onChangeRef.current(md);
        } catch (err) {
          onErrorRef.current(err instanceof Error ? err.message : String(err));
        }
        emitSelection(ed);
      },
      onSelectionUpdate({ editor: ed }) {
        emitSelection(ed);
      },
    });

    editorRef.current = editor;
    lastEmittedRef.current = source;
    emitSelection(editor);

    return () => {
      editor.destroy();
      editorRef.current = null;
      el.innerHTML = '';
    };
  }, [logos.length]);

  // Sync external source updates (switching resumes, restoring snapshot, switching from Markdown mode)
  useEffect(() => {
    const editor = editorRef.current;
    if (!editor || source === lastEmittedRef.current) return;
    try {
      const doc = markdownToDocument(source);
      editor.commands.setContent(doc, { emitUpdate: false });
      lastEmittedRef.current = source;
    } catch (err) {
      onErrorRef.current(err instanceof Error ? err.message : String(err));
    }
  }, [source]);

  useImperativeHandle(ref, () => ({
    toggleBold() {
      editorRef.current?.chain().focus().toggleBold().run();
    },
    setLink(href) {
      const ed = editorRef.current;
      if (!ed) return;
      if (!href) {
        ed.chain().focus().unsetMark('link').run();
      } else {
        ed.chain().focus().setMark('link', { href }).run();
      }
    },
    setFontSize(size) {
      const ed = editorRef.current;
      if (!ed) return;
      if (size === null) {
        ed.chain().focus().unsetMark('fontSize').run();
      } else if (validSize(size)) {
        ed.chain().focus().setMark('fontSize', { size }).run();
      }
    },
    insertLogo(id, size = 10.5) {
      const ed = editorRef.current;
      if (!ed || !validSize(size, true)) return;
      ed.chain().focus().insertContent({ type: 'logo', attrs: { id, size } }).run();
    },
    setLogoSize(size) {
      const ed = editorRef.current;
      if (!ed || !validSize(size, true)) return;
      const pos = selectedLogoPosRef.current;
      if (pos === null || ed.state.doc.nodeAt(pos)?.type.name !== 'logo') {
        onErrorRef.current('请先点击选中正文中的图标后再调整尺寸');
        return;
      }
      ed.chain().setNodeSelection(pos).updateAttributes('logo', { size }).focus().run();
    },
    insertBlock(kind) {
      const ed = editorRef.current;
      if (!ed) return;
      const blocks = {
        section: { type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: '新章节' }] },
        entry: {
          type: 'entry',
          content: ['公司 / 项目', '角色 / 职位', '2025–2026'].map((t) => ({
            type: 'entryField',
            content: [{ type: 'text', text: t }],
          })),
        },
        paragraph: { type: 'paragraph' },
        bullet: { type: 'bulletList', content: [{ type: 'listItem', content: [{ type: 'paragraph' }] }] },
      };
      ed.chain().focus().insertContent(blocks[kind]).run();
    },
    undo() {
      editorRef.current?.chain().focus().undo().run();
    },
    redo() {
      editorRef.current?.chain().focus().redo().run();
    },
  }));

  const paperStyle = {
    '--paper-accent': template?.layout.accent_color || '#1f2937',
    '--paper-body': template?.layout.body_color || '#262626',
    '--paper-muted': template?.layout.muted_color || '#5a6472',
    '--paper-link': template?.layout.link_color || '#1d4ed8',
  } as React.CSSProperties;

  return <div className="paper-card" style={paperStyle} ref={hostRef} />;
});
