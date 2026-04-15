# PRD 4: Knowledge Retrieval (RAG)

LLMs exhibit substantial capabilities in generating human-like text. However, their knowledge base is typically confined to the data on which they were trained, limiting their access to real-time information, specific company data, or highly specialized details. Knowledge Retrieval (RAG, or Retrieval Augmented Generation), addresses this limitation. RAG enables LLMs to access and integrate external, current, and context-specific information, thereby enhancing the accuracy, relevance, and factual basis of their outputs.

For AI agents, this is crucial as it allows them to ground their actions and responses in real-time, verifiable data beyond their static training. This capability enables them to perform complex tasks accurately, such as accessing the latest company policies or checking current inventory.

---

## Knowledge Retrieval (RAG) Pattern Overview

The Knowledge Retrieval (RAG) pattern significantly enhances the capabilities of LLMs by granting them access to external knowledge bases before generating a response. Instead of relying solely on their internal, pre-trained knowledge, RAG allows LLMs to "look up" information.

When a user poses a question, the system first scours a vast external knowledge base for relevant information. This search is "semantic search" that understands the user's intent. These extracted pieces are then "augmented" to the original prompt, creating a richer query. Finally, this enhanced prompt is sent to the LLM.

**Benefits of RAG:**
- Allows LLMs to access **up-to-date information**
- Reduces the risk of **hallucination**
- Enables use of **specialized knowledge** from internal documents
- Provides **citations** for verifiability

---

## Core Concepts

### Embeddings

Embeddings are numerical representations of text in the form of vectors. The key idea is to capture semantic meaning and relationships between different pieces of text in a mathematical space. Words or phrases with similar meanings have embeddings that are closer together in vector space.

### Text Similarity

Text similarity refers to the measure of how alike two pieces of text are. This can be lexical (word overlap) or semantic (meaning-based). In RAG, text similarity is crucial for finding relevant information corresponding to a user's query.

### Semantic Similarity and Distance

Semantic similarity focuses purely on the meaning and context of text. Semantic distance is the inverse—high similarity implies low distance. RAG relies on finding documents with the smallest semantic distance to the user's query.

### Chunking of Documents

Chunking breaks down large documents into smaller, manageable pieces. The way documents are chunked is important for preserving context. Strategies might break documents into sections, paragraphs, or sentences.

### Vector Databases

A vector database is a specialized database designed to store and query embeddings efficiently. They excel at semantic search by storing text as numerical vectors and finding results based on conceptual meaning, not just keyword overlap.

---

## RAG Challenges

- **Fragmented Information**: Information needed may be spread across multiple documents.
- **Quality Dependency**: Effectiveness depends on chunking and retrieval quality.
- **Contradictory Sources**: Synthesizing information from conflicting sources is challenging.
- **Maintenance**: Knowledge bases require periodic reconciliation to stay current.
- **Performance Impact**: Increases latency, operational costs, and token usage.

---

## GraphRAG

GraphRAG is an advanced form of RAG that utilizes a knowledge graph instead of a simple vector database. It answers complex queries by navigating explicit relationships between data entities. A key advantage is its ability to synthesize answers from information fragmented across multiple documents.

**Use cases**: Complex financial analysis, connecting companies to market events, scientific research.

**Drawbacks**: Significant complexity, cost, and expertise required to build and maintain.

---

## Agentic RAG

Agentic RAG introduces a reasoning and decision-making layer to enhance information extraction reliability. An "agent" acts as a critical gatekeeper that actively evaluates the quality, relevance, and completeness of retrieved data.

**Capabilities:**
1. **Reflection and Source Validation**: Prioritizes current, authoritative sources.
2. **Knowledge Conflict Reconciliation**: Identifies and resolves contradictory information.
3. **Multi-step Reasoning**: Decomposes complex questions into sub-queries.
4. **Knowledge Gap Identification**: Uses external tools when internal knowledge is insufficient.

**Challenges:**
- Increased complexity and cost
- Higher latency
- Agent reasoning can introduce new errors

---

## Practical Applications & Use Cases

- **Enterprise Search and Q&A**: Internal chatbots responding to employee inquiries using HR policies, manuals, and product specs.
- **Customer Support**: Precise responses using product manuals, FAQs, and support tickets.
- **Personalized Content Recommendation**: Semantically related content recommendations.
- **News Summarization**: Integration with real-time news feeds for current event summaries.

---

## Hands-On Code Example (ADK)

### Using Google Search

```python
from google.adk.tools import google_search
from google.adk.agents import Agent

search_agent = Agent(
    name="research_assistant",
    model="gemini-2.0-flash-exp",
    instruction="You help users research topics. When asked, use the Google Search tool",
    tools=[google_search]
)
```

### Using Vertex AI RAG

```python
from google.adk.memory import VertexAiRagMemoryService

RAG_CORPUS_RESOURCE_NAME = "projects/your-gcp-project-id/locations/us-central1/ragCorpora/your-corpus-id"

memory_service = VertexAiRagMemoryService(
    rag_corpus=RAG_CORPUS_RESOURCE_NAME,
    similarity_top_k=5,
    vector_distance_threshold=0.7
)
```

---

## Hands-On Code Example (LangChain)

```python
import os
import requests
from langchain_community.document_loaders import TextLoader
from langchain_core.documents import Document
from langchain_core.prompts import ChatPromptTemplate
from langchain_core.output_parsers import StrOutputParser
from langchain_community.embeddings import OpenAIEmbeddings
from langchain_community.vectorstores import Weaviate
from langchain_openai import ChatOpenAI
from langchain.text_splitter import CharacterTextSplitter
from langgraph.graph import StateGraph, END
import weaviate
from weaviate.embedded import EmbeddedOptions

# Load data
url = "https://github.com/langchain-ai/langchain/blob/master/docs/docs/how_to/state_of_the_union.txt"
res = requests.get(url)
with open("state_of_the_union.txt", "w") as f:
    f.write(res.text)

loader = TextLoader('./state_of_the_union.txt')
documents = loader.load()

# Chunk documents
text_splitter = CharacterTextSplitter(chunk_size=500, chunk_overlap=50)
chunks = text_splitter.split_documents(documents)

# Embed and store in Weaviate
client = weaviate.Client(embedded_options=EmbeddedOptions())
vectorstore = Weaviate.from_documents(client=client, documents=chunks, embedding=OpenAIEmbeddings(), by_text=False)

retriever = vectorstore.as_retriever()
llm = ChatOpenAI(model_name="gpt-3.5-turbo", temperature=0)

# Define LangGraph nodes
class RAGGraphState(dict):
    question: str
    documents: list
    generation: str

def retrieve_documents_node(state):
    question = state["question"]
    documents = retriever.invoke(question)
    return {"documents": documents, "question": question, "generation": ""}

def generate_response_node(state):
    question = state["question"]
   documents"]
    template = """Answer documents = state[" based on the following context:
    Question: {question}
    Context: {context}
    Answer:"""
    prompt = ChatPromptTemplate.from_template(template)
    context = "\n\n".join([doc.page_content for doc in documents])
    rag_chainm | StrOutput = prompt | llParser()
    generation = rag_chain.invoke({"context": context, "question": question})
    return {"question": question, "documents": documents, "generation": generation}

# Build and compile graph
workflow = StateGraph(RAGGraphState)
workflow.add_node("retrieve", retrieve_documents_node)
workflow.add_node("generate", generate_response_node)
workflow.set_entry_point("retrieve")
workflow.add_edge("retrieve", "generate")
workflow.add_edge("generate", END)
app = workflow.compile()

# Run
if __name__ == "__main__":
    query = "What did the president say about Justice Breyer"
    for s in app.stream({"question": query}):
        print(s)
```

---

## At a Glance

### What

LLMs are limited by static training data, lacking real-time or proprietary information.

### Why

RAG connects LLMs to external knowledge sources, retrieving relevant snippets and augmenting prompts to enable accurate, verifiable responses grounded in external data.

### Rule of Thumb

Use this pattern when you need an LLM to answer questions based on specific, up-to-date, or proprietary information not in its training data.

---

## Key Takeaways

- **RAG** enhances LLMs by accessing external, up-to-date information.
- Process involves **retrieval** and **augmentation**.
- Reduces **hallucinations** and enables **domain-specific** knowledge.
- **GraphRAG** uses knowledge graphs for complex queries.
- **Agentic RAG** adds reasoning for validation and synthesis.
- Transforms LLMs from **closed-book** to **open-book** reasoners.

---

## Conclusion

RAG addresses the core limitation of LLMs' static knowledge by connecting them to external data sources. By grounding outputs in verifiable data, RAG significantly reduces factual errors and enables the use of proprietary information. Agentic RAG and GraphRAG represent advanced evolutions that add reasoning layers for even greater reliability and depth.

---

## References

1. Lewis, P., et al. (2020). Retrieval-Augmented Generation for Knowledge-Intensive NLP Tasks. https://arxiv.org/abs/2005.11401
2. Google Cloud Vertex AI RAG Corpus. https://cloud.google.com/vertex-ai/generative-ai/docs/rag-engine/manage-your-rag-corpus
3. Retrieval-Augmented Generation with Graphs (GraphRAG). https://arxiv.org/abs/2501.00309
