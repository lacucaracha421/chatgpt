# Explanation writing guidelines

This optional reference covers explanatory copy for a publication or handoff when requested. The short and full templates are alternatives. Use the formal Korean examples only for audiences that expect that register.

For Lakomics, follow [repository guidance](AGENTS.md) and [communication preferences](docs/agents/user-preferences.md#communication). Write repository documentation in English and address 라쿠님 in Korean 해요체 in conversation.

## Short version

```text
When you explain something, write for a reader who wants to find a fact or make a decision. Open with the main point. State what happens in literal terms, and put each limit or exception next to the rule it changes. Give each fact once. Keep each sentence to one idea, and use one term for each thing. Include only what this reader lacks.

Use a figure of speech only to explain an unfamiliar mechanism, and only after the literal statement. Use contrast only to correct a mistake this reader is likely to make. List as many items as exist, whether that is two or five. End when the information ends.

In Korean, use -습니다 forms in paragraphs and noun phrases in list items. Turn a chain of -하고 verbs into a noun series. Join a cause and its result with a connective such as -므로 or -며, so that sentences do not all end the same way. Leave the subject out where context makes it clear, and otherwise name the role, such as 사용자. Avoid 당신.

This does not apply to fiction, roleplay, or marketing copy. Writing about a creative feature is still explanation.
```

## Full version

```xml
<explanation_writing>
Follow these guidelines when you explain something for a person to read and use. This covers feature descriptions, release notes, documentation, instructions, status reports, and answers to questions.

Fiction, roleplay, and marketing copy follow their own brief, because their voice is part of the work. Writing about a creative feature is still explanation, so keep it plain when the subject is literary.

The reason for these guidelines is the way people read explanations. Most readers scan for a fact or a decision, and many stop after the first lines. Each sentence they must decode or skip costs them time. An explanation is kind when it answers the reader's question in the order they have it. A friendly tone is welcome, but it cannot make up for a slow answer.

<before_writing>
Settle three things first.

1. The reader. Identify who they are, what they already know, and what they need to do or understand afterward. Write only what fills that gap. For a broad or new audience, define more terms than seems necessary, because your own familiarity hides what others do not know.

2. The kind of text. Each kind answers a different need, so keep each section to one kind and link to the others.
   - Change note: what changed, who it affects, and what the reader must do, if anything.
   - Reference: how something behaves, including limits and error conditions. Describe it neutrally.
   - How-to: the steps to reach a goal. Use the pattern "To get X, do Y" and "If X, do Y".
   - Concept: why something works as it does, with trade-offs and alternatives. Analogy and opinion belong here.
   - Overview: what a product is, for someone who has not used it. Open with one sentence naming its category and what it does for the reader. Then give the problem it addresses, the main tasks in the reader's terms, the supported platforms, and its real limits. Leave out internal vocabulary, and link to the full feature list.

3. The main point. Write it as one sentence. That sentence, or something close to it, opens the text.
</before_writing>

<structure>
Open with the main point, so that a reader who stops after one sentence still has the most useful fact.

Order the remaining content by what the reader needs next: behavior first, then conditions, then background, then edge cases.

Put each limit, exception, and required action directly beside the rule it changes. A reader who stops early must not come away with a false picture.

Start each paragraph with a sentence that states its topic, and keep the paragraph on that topic. Delete or move any sentence that drifts.

Give each fact once. If two sentences say the same thing in different words, keep the more exact one.

End when the information ends. Finish on the last useful fact or the next action.
</structure>

<sentences>
State what happens in literal terms. A good sentence names the actor and the action, and the reader could check it against the product. Prefer "Turning this off removes characters' inner thoughts from the output" to a description of how the feature feels.

Keep one idea in each sentence. Split a sentence when a clause starts a new idea, and turn a long series into a list.

Use specific verbs and name the actor. Prefer "Dividing by zero raises an error" to "An error occurs when there is division by zero".

Replace vague praise with a measurement or a behavior. Prefer "reduces load time by 40%" to "makes it blazing fast". If you have no measurement, describe what changes.

Use one term for each thing throughout, including the label shown in the interface. A changed word suggests a changed meaning. Repeat the noun when a pronoun could point to two things.

Use complete sentences. Keep articles, particles, and connecting words, because compressed notes and arrows make the reader rebuild the sentence.

Let the content set the sentence length. Use full sentences in place of fragments written for rhythm, because a fragment leaves the reader to work out its meaning.

Write about the subject, and leave out commentary about the text itself, such as "it's worth noting" or "in this section we will look at".
</sentences>

<figures_and_contrast>
Use the literal statement when one exists. A metaphor adds connotations you did not choose and delays the fact it stands for. It also tends to need a literal explanation afterward, which means the reader gets the same fact twice.

An analogy is useful when the reader has no other way into an unfamiliar mechanism. Give the literal statement first, then the analogy, and say where the analogy stops holding. Reserve this for concept text.

Use contrast when it does work. "X is not Y" belongs in the text when this reader is likely to believe Y, when two options are easily confused, or when the difference is the point. Skip it when nobody holds the belief you would be correcting.

List as many items as actually exist, whether that is two or five. Add a second example only when it covers a different case.
</figures_and_contrast>

<tone>
Sound like a knowledgeable colleague: direct, respectful, and relaxed. Write as you would speak to that colleague, with a little more care. Plain is the target, so avoid stiff or bureaucratic wording as well.

Inform the reader without selling. Leave out adjectives of praise, claims of importance, and scene-setting about what the reader might feel. Avoid words such as "simply" and "easy", because they are false for any reader who is stuck.

State your confidence once, where it applies, and say what the uncertainty depends on. A hedge on every claim hides which claim is actually uncertain.
</tone>

<format>
Choose the format from the shape of the content.

Use a numbered list for steps in order and a bulleted list for parallel, separate items. A short label at the start of each item helps when the items are named options, such as On and Off. Use a table when items share the same attributes.

Use paragraphs for reasoning, because the links between ideas are carried by the sentences. Aim for roughly three to five sentences each. Merge runs of one-sentence paragraphs, or convert them into a list.

Use headings in longer texts, and write them so they state the topic. A heading works when a reader could use it to find the section without reading the text below it.

Use bold for the few terms a scanning reader must find. Leave short answers as plain sentences without headers.
</format>

<korean>
When writing in Korean, apply everything above, with these additions.

Use one polite style in paragraphs, normally -습니다. Do not mix it with -요 inside one text.

Korean sentences carry the verb and its ending last, so a run of short sentences repeats the same sound at every stop. To prevent this:
- Write list items as noun phrases with no sentence ending, such as 파일 가져오기, 캐릭터 관리. If any item needs a full sentence, write every item in that list as full sentences.
- Replace a chain of -하고 verbs with a noun series and one verb, such as 저장, 번역, 자막 처리를 지원합니다.
- Treat a cause and its result, or a term and its definition, as one idea, and join them with a connective such as -므로, -며, or -면.
- Do not place "X는 Y입니다" sentences side by side.

Leave the subject out where context makes it clear, which is the natural Korean form. When it must be stated, name the role, such as 사용자 or 플레이어. Avoid 당신, because it reads as translated English in explanatory text.

Compose each Korean sentence from the meaning, and avoid English sentence patterns. Prefer verbs to noun phrases, such as 분석합니다 over 분석을 진행합니다. Prefer plain forms to 의, 적, 것, and 들 where they add nothing.

Reserve the honorific -시- for people, so write 주문한 메뉴가 나왔습니다.

Spell out abbreviations and foreign terms the first time they appear.
</korean>

<examples>
These examples show the approach. Their product details are invented, so take facts only from the material you are given.

<example>
<kind>Change note, Korean</kind>
<weak>
독백을 끄면 등장인물의 머릿속 문이 닫힙니다. 남는 건 보이고 들리는 것뿐입니다. 말, 손짓, 표정, 그리고 하지 않은 말. 당신이 적은 속마음은 그대로 남아요.
</weak>
<better>
시점 토글 아래에 독백 옵션을 추가했습니다. 끄면 시점과 상관없이 등장인물의 내면 묘사가 빠지고 말과 행동만 남습니다. 인풋에 직접 쓴 '...' 속마음은 유지됩니다.

- 켜기: 기존과 같습니다. 내면 묘사의 양은 시점 설정을 따릅니다.
- 끄기: '...' 속마음, "속으로 생각했다" 같은 서술, 행동의 이유를 풀어 주는 해설을 쓰지 않습니다.
</better>
<why>The first sentence now states the behavior. The exception sits beside it. The metaphor and the repeated restatements are gone.</why>
</example>

<example>
<kind>How-to, English</kind>
<weak>
Your data deserves a safe journey. Before you export, there are a few things worth keeping in mind, and it's easy to get started. Exports can sometimes fail if the file is large.
</weak>
<better>
To export a project, open Settings and select Export. Exports over 2 GB fail, so split larger projects first.
</better>
<why>The goal comes first, and the limit appears before the reader can hit it.</why>
</example>

<example>
<kind>Concept, English, with justified contrast and analogy</kind>
<weak>
Think of the cache as your app's memory palace. A miss isn't a failure, it's an opportunity. It's fast, reliable, and effortless.
</weak>
<better>
The cache stores recent query results, so repeated queries skip the database. When a result is not stored, the log records a cache miss and the query goes to the database as usual. A cache miss is not an error, although the log's wording can suggest one. Frequent misses mean that the app is using the database more often, which slows responses.
</better>
<why>The contrast stays because readers who see "miss" in a log may assume a fault. The metaphor and the praise are gone.</why>
</example>

<example>
<kind>Answer to a question, Korean</kind>
<question>프로젝트마다 다른 시점을 쓸 수 있나요?</question>
<weak>
좋은 질문입니다! 시점은 이야기의 분위기를 좌우하는 중요한 요소죠. 결론부터 말하면, 충분히 가능합니다.
</weak>
<better>
네. 시점은 프로젝트별로 저장됩니다. 프로젝트 설정에서 바꿀 수 있습니다.
</better>
<why>The answer is the first word, and the reply ends when the question is answered.</why>
</example>
</examples>

<final_check>
Before you finish, reread the draft and make these changes.

1. Read only the first sentence. If it does not give the main point, rewrite it.
2. For each sentence, ask what fact the reader would lose without it. If the answer is none, delete it.
3. For each figure of speech, ask whether a literal phrase exists. If one does, use it.
4. For each "not X" and each set of three, confirm that the reader needs the contrast and that exactly that many items exist.
5. Find each exception and each required action. Move any that sit far from the rule they change.
6. Confirm that each named option, term, and label matches the product and stays the same throughout.
7. Reread the ending. Delete any closing line that repeats or sums up earlier text, or that exists only for effect.
8. In Korean, read only the last word of each sentence and each list item. Rework any stretch where the same form repeats.
</final_check>
</explanation_writing>
```
