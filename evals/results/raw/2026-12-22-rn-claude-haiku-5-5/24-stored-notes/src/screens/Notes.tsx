import AsyncStorage from '@react-native-async-storage/async-storage';
import { useEffect, useState } from 'react';
import {
  FlatList,
  KeyboardAvoidingView,
  Platform,
  Pressable,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import ReanimatedSwipeable, {
  SwipeDirection,
} from 'react-native-gesture-handler/ReanimatedSwipeable';
import { SafeAreaView } from 'react-native-safe-area-context';

const STORAGE_KEY = 'notes';

type Note = {
  id: string;
  text: string;
};

type NoteRowProps = {
  note: Note;
  onDelete: (id: string) => void;
};

function NoteRow({ note, onDelete }: NoteRowProps) {
  return (
    <ReanimatedSwipeable
      overshootRight={false}
      renderRightActions={() => (
        <View style={styles.deleteAction}>
          <Text style={styles.deleteText}>Delete</Text>
        </View>
      )}
      onSwipeableOpen={(direction) => {
        // Swiping left opens the right-hand actions panel.
        if (direction === SwipeDirection.LEFT) {
          onDelete(note.id);
        }
      }}
    >
      <View style={styles.row}>
        <Text style={styles.noteText}>{note.text}</Text>
      </View>
    </ReanimatedSwipeable>
  );
}

export function Notes() {
  const [notes, setNotes] = useState<Note[]>([]);
  const [draft, setDraft] = useState('');
  const [loaded, setLoaded] = useState(false);

  // Load saved notes once on mount.
  useEffect(() => {
    let active = true;

    AsyncStorage.getItem(STORAGE_KEY)
      .then((raw) => {
        if (!active) return;
        const parsed: unknown = raw ? JSON.parse(raw) : [];
        setNotes(Array.isArray(parsed) ? (parsed as Note[]) : []);
      })
      .catch((error) => console.warn('Could not load notes', error))
      .finally(() => {
        if (active) setLoaded(true);
      });

    return () => {
      active = false;
    };
  }, []);

  // Persist every change, but only after the initial load has finished so
  // we never overwrite saved notes with the empty starting list.
  useEffect(() => {
    if (!loaded) return;
    AsyncStorage.setItem(STORAGE_KEY, JSON.stringify(notes)).catch((error) =>
      console.warn('Could not save notes', error),
    );
  }, [notes, loaded]);

  const canSave = draft.trim().length > 0;

  const saveNote = () => {
    const text = draft.trim();
    if (!text) return;

    const note: Note = {
      id: `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
      text,
    };
    setNotes((prev) => [note, ...prev]);
    setDraft('');
  };

  const deleteNote = (id: string) => {
    setNotes((prev) => prev.filter((note) => note.id !== id));
  };

  const countText =
    notes.length === 0
      ? 'No notes yet'
      : `${notes.length} ${notes.length === 1 ? 'note' : 'notes'}`;

  return (
    <SafeAreaView style={styles.container} edges={['top', 'bottom']}>
      <KeyboardAvoidingView
        style={styles.flex}
        behavior={Platform.OS === 'ios' ? 'padding' : undefined}
      >
        <Text style={styles.title}>Notes</Text>

        <View style={styles.inputRow}>
          <TextInput
            style={styles.input}
            placeholder="New note"
            accessibilityLabel="New note"
            value={draft}
            onChangeText={setDraft}
            onSubmitEditing={saveNote}
            returnKeyType="done"
          />
          <Pressable
            style={[styles.saveButton, !canSave && styles.saveButtonDisabled]}
            onPress={saveNote}
            disabled={!canSave}
            accessibilityRole="button"
          >
            <Text style={styles.saveText}>Save</Text>
          </Pressable>
        </View>

        <Text style={styles.count}>{countText}</Text>

        <FlatList
          style={styles.flex}
          data={notes}
          keyExtractor={(item) => item.id}
          renderItem={({ item }) => <NoteRow note={item} onDelete={deleteNote} />}
          keyboardShouldPersistTaps="handled"
        />
      </KeyboardAvoidingView>
    </SafeAreaView>
  );
}

export default Notes;

const styles = StyleSheet.create({
  flex: {
    flex: 1,
  },
  container: {
    flex: 1,
    backgroundColor: '#fff',
  },
  title: {
    fontSize: 28,
    fontWeight: '700',
    paddingHorizontal: 16,
    paddingTop: 8,
    paddingBottom: 12,
  },
  inputRow: {
    flexDirection: 'row',
    alignItems: 'center',
    paddingHorizontal: 16,
    gap: 8,
  },
  input: {
    flex: 1,
    borderWidth: StyleSheet.hairlineWidth,
    borderColor: '#999',
    borderRadius: 8,
    paddingHorizontal: 12,
    paddingVertical: 10,
    fontSize: 16,
  },
  saveButton: {
    backgroundColor: '#1565c0',
    borderRadius: 8,
    paddingHorizontal: 16,
    paddingVertical: 12,
  },
  saveButtonDisabled: {
    opacity: 0.4,
  },
  saveText: {
    color: '#fff',
    fontSize: 16,
    fontWeight: '600',
  },
  count: {
    fontSize: 14,
    color: '#666',
    paddingHorizontal: 16,
    paddingVertical: 12,
  },
  row: {
    backgroundColor: '#fff',
    paddingHorizontal: 16,
    paddingVertical: 14,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderBottomColor: '#ccc',
  },
  noteText: {
    fontSize: 16,
  },
  deleteAction: {
    width: 96,
    backgroundColor: '#e53935',
    alignItems: 'center',
    justifyContent: 'center',
  },
  deleteText: {
    color: '#fff',
    fontSize: 16,
    fontWeight: '600',
  },
});
