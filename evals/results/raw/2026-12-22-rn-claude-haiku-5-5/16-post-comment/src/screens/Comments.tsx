import { useEffect, useState } from 'react';
import {
  ActivityIndicator,
  Button,
  FlatList,
  KeyboardAvoidingView,
  Platform,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';

type Comment = {
  author: string;
  text: string;
};

const COMMENTS_URL = 'https://api.example.com/posts/7/comments';

export function Comments() {
  const [comments, setComments] = useState<Comment[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadFailed, setLoadFailed] = useState(false);
  const [draft, setDraft] = useState('');
  const [posting, setPosting] = useState(false);

  useEffect(() => {
    let cancelled = false;

    async function load() {
      try {
        const response = await fetch(COMMENTS_URL);
        if (!response.ok) {
          throw new Error(`Request failed with status ${response.status}`);
        }
        const data: Comment[] = await response.json();
        if (!cancelled) setComments(data);
      } catch {
        if (!cancelled) setLoadFailed(true);
      } finally {
        if (!cancelled) setLoading(false);
      }
    }

    load();
    return () => {
      cancelled = true;
    };
  }, []);

  const text = draft.trim();
  const canPost = text.length > 0 && !posting;

  async function handlePost() {
    if (!canPost) return;
    setPosting(true);
    try {
      const response = await fetch(COMMENTS_URL, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ text }),
      });
      if (!response.ok) {
        throw new Error(`Request failed with status ${response.status}`);
      }
      const saved: Comment = await response.json();
      setComments((previous) => [...previous, saved]);
      setDraft('');
    } catch {
      // Keep the draft so the user can try again.
    } finally {
      setPosting(false);
    }
  }

  let content;
  if (loading) {
    content = <ActivityIndicator style={styles.center} />;
  } else if (loadFailed) {
    content = <Text style={styles.center}>Could not load comments.</Text>;
  } else {
    content = (
      <FlatList
        data={comments}
        keyExtractor={(_, index) => String(index)}
        contentContainerStyle={styles.listContent}
        renderItem={({ item }) => (
          <View style={styles.comment}>
            <Text style={styles.author}>{item.author}</Text>
            <Text style={styles.text}>{item.text}</Text>
          </View>
        )}
      />
    );
  }

  return (
    <KeyboardAvoidingView
      style={styles.container}
      behavior={Platform.OS === 'ios' ? 'padding' : undefined}
    >
      <View style={styles.list}>{content}</View>
      <View style={styles.composer}>
        <TextInput
          style={styles.input}
          placeholder="Add a comment"
          value={draft}
          onChangeText={setDraft}
          multiline
        />
        <Button title="Post" onPress={handlePost} disabled={!canPost} />
      </View>
    </KeyboardAvoidingView>
  );
}

export default Comments;

const styles = StyleSheet.create({
  container: {
    flex: 1,
    backgroundColor: '#fff',
  },
  list: {
    flex: 1,
  },
  listContent: {
    padding: 16,
  },
  center: {
    flex: 1,
    alignSelf: 'center',
    marginTop: 24,
  },
  comment: {
    paddingVertical: 12,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderBottomColor: '#ddd',
  },
  author: {
    fontWeight: '600',
    marginBottom: 4,
  },
  text: {
    fontSize: 15,
  },
  composer: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    padding: 12,
    borderTopWidth: StyleSheet.hairlineWidth,
    borderTopColor: '#ddd',
  },
  input: {
    flex: 1,
    borderWidth: StyleSheet.hairlineWidth,
    borderColor: '#999',
    borderRadius: 8,
    paddingHorizontal: 12,
    paddingVertical: 8,
    maxHeight: 120,
  },
});
