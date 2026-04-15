# PRD 16: Resource-Aware Optimization

Resource-Aware Optimization enables intelligent agents to dynamically monitor and manage computational, temporal, and financial resources during operation. This differs from simple planning, which primarily focuses on action sequencing. Resource-Aware Optimization requires agents to make decisions regarding action execution to achieve goals within specified resource budgets or to optimize efficiency.

For example, consider an agent tasked with analyzing a large dataset for a financial analyst. If the analyst needs a preliminary report immediately, the agent might use a faster, more affordable model to quickly summarize key trends. However, if the analyst requires a highly accurate forecast for a critical investment decision and has a larger budget and more time, the agent would allocate more resources to utilize a powerful, slower, but more precise predictive model.

---

## Practical Applications & Use Cases

- **Cost-Optimized LLM Usage**: An agent deciding whether to use a large, expensive LLM for complex tasks or a smaller, more affordable one for simpler queries.
- **Latency-Sensitive Operations**: In real-time systems, an agent chooses a faster but potentially less comprehensive reasoning path.
- **Energy Efficiency**: For agents deployed on edge devices with limited power.
- **Fallback for Service Reliability**: An agent automatically switches to a backup model when the primary is unavailable.
- **Data Usage Management**: An agent opting for summarized data retrieval instead of full dataset downloads.
- **Adaptive Task Allocation**: In multi-agent systems, agents self-assign tasks based on computational load.

---

## Hands-On Code Example

### Multi-Agent Architecture with Different Models

```python
from google.adk.agents import Agent

# Agent using the more expensive Gemini Pro 2.5
gemini_pro_agent = Agent(
    name="GeminiProAgent",
    model="gemini-2.5-pro",
    description="A highly capable agent for complex queries.",
    instruction="You are an expert assistant for complex problem-solving."
)

# Agent using the less expensive Gemini Flash 2.5
gemini_flash_agent = Agent(
    name="GeminiFlashAgent",
    model="gemini-2.5-flash",
    description="A fast and efficient agent for simple queries.",
    instruction="You are a quick assistant for straightforward questions."
)
```

### Router Agent

```python
from google.adk.agents import Agent, BaseAgent
from google.adk.events import Event
from google.adk.agents.invocation_context import InvocationContext

class QueryRouterAgent(BaseAgent):
    name: str = "QueryRouter"
    description: str = "Routes user queries to the appropriate LLM agent based on complexity."

    async def _run_async_impl(self, context: InvocationContext):
        user_query = context.current_message.text
        query_length = len(user_query.split())

        if query_length < 20:
            print(f"Routing to Gemini Flash Agent for short query")
            response = await gemini_flash_agent.run_async(context.current_message)
            yield Event(author=self.name, content=f"Flash Agent processed: {response}")
        else:
            print(f"Routing to Gemini Pro Agent for long query")
            response = await gemini_pro_agent.run_async(context.current_message)
            yield Event(author=self.name, content=f"Pro Agent processed: {response}")
```

### Critique Agent for Quality Assurance

```python
CRITIC_SYSTEM_PROMPT = """
You are the **Critic Agent**, serving as the quality assurance arm of our collaborative research assistant system. Your primary function is to **meticulously review and challenge** information from the Researcher Agent, guaranteeing **accuracy, completeness, and unbiased presentation**.
"""
```

---

## Hands-On Code with OpenAI

```python
import os
import requests
import json
from openai import OpenAI
from dotenv import load_dotenv

load_dotenv()
client = OpenAI(api_key=os.getenv("OPENAI_API_KEY"))

def classify_prompt(prompt: str) -> dict:
    system_message = {
        "role": "system",
        "content": """Classify the user prompt into one of three categories ONLY:
        - simple (direct factual questions)
        - reasoning (logic, math, or multi-step inference)
        - internet_search (current events, recent data)
        Respond ONLY with JSON like: { "classification": "simple" }"""
    }
    response = client.chat.completions.create(
        model="gpt-4o",
        messages=[system_message, {"role": "user", "content": prompt}],
        temperature=1
    )
    return json.loads(response.choices[0].message.content)

def google_search(query: str) -> list:
    # Google Custom Search API implementation
    pass

def generate_response(prompt: str, classification: str, search_results=None) -> str:
    if classification == "simple":
        model = "gpt-4o-mini"
    elif classification == "reasoning":
        model = "o4-mini"
    elif classification == "internet_search":
        model = "gpt-4o"
        # Use search_results as context
    response = client.chat.completions.create(
        model=model,
        messages=[{"role": "user", "content": prompt}],
    )
    return response.choices[0].message.content, model

def handle_prompt(prompt: str) -> dict:
    classification = classify_prompt(prompt)["classification"]
    search_results = None
    if classification == "internet_search":
        search_results = google_search(prompt)
    answer, model = generate_response(prompt, classification, search_results)
    return {"classification": classification, "response": answer, "model": model}
```

---

## Hands-On Code Example (OpenRouter)

OpenRouter offers unified access to hundreds of AI models with automated failover and cost-optimization.

```python
import requests
import json

response = requests.post(
    url="https://openrouter.ai/api/v1/chat/completions",
    headers={"Authorization": "Bearer <OPENROUTER_API_KEY>"},
    data=json.dumps({
        "model": "openai/gpt-4o",
        "messages": [{"role": "user", "content": "What is the meaning of life?"}]
    })
)
```

### Automated Model Selection

```python
{"model": "openrouter/auto"}  # Routes to optimized model
```

### Sequential Model Fallback

```python
{"models": ["anthropic/claude-3.5-sonnet", "gryphe/mythomax-l2-13b"]}  # Automatic failover
```

---

## Beyond Dynamic Model Switching

Additional optimization techniques:

- **Adaptive Tool Use & Selection**: Choosing the most appropriate tool based on cost, latency
- **Contextual Pruning & Summarization**: Minimizing token count by summarizing history
- **Proactive Resource Prediction**: Forecasting future workloads
- **Cost-Sensitive Exploration**: Managing communication costs in multi-agent systems
- **Energy-Efficient Deployment**: Minimizing battery consumption on edge devices
- **Parallelization & Distributed Computing**: Distributing workloads across machines
- **Learned Resource Allocation Policies**: Adapting based on feedback
- **Graceful Degradation**: Maintaining operation under severe constraints

---

## At a Glance

### What

Resource-Aware Optimization addresses the challenge of managing computational, temporal, and financial resources in intelligent systems. Without dynamic management, systems cannot adapt to varying task complexities or operate within budgetary constraints.

### Why

Build an agentic system with a "Router Agent" to classify request complexity and forward to appropriate models (fast/cheap for simple, powerful/expensive for complex). A "Critique Agent" can refine the process by evaluating response quality.

### Rule of Thumb

Use this pattern when operating under strict financial budgets, building latency-sensitive applications, deploying on resource-constrained hardware, or managing complex multi-step workflows.

---

## Key Takeaways

- **Resource-Aware Optimization** is essential for intelligent agents to manage computational, temporal, and financial resources dynamically.
- **Multi-Agent Architecture** enables modular design with specialized agents for routing, answering, and critique.
- **Dynamic, LLM-Driven Routing** directs queries to appropriate models based on complexity and budget.
- **Critique Agent** provides feedback for self-correction and refining routing logic.
- **Scaling Inference Law**: Performance relates to computational resources allocated during inference.

---

## Conclusion

Resource-aware optimization is essential for developing intelligent agents that operate efficiently within real-world constraints. By managing computational, temporal, and financial resources, agents can achieve optimal performance and cost-effectiveness. Techniques such as dynamic model switching, adaptive tool use, and contextual pruning are crucial for attaining these efficiencies. Integrating these principles into agent design is fundamental for building scalable, robust, and sustainable AI systems.

---

## References

1. Google's Agent Development Kit (ADK): https://google.github.io/adk-docs/
2. Gemini Flash 2.5 & Gemini 2.5 Pro: https://aistudio.google.com/
3. OpenRouter: https://openrouter.ai/docs/quickstart
