# PRD 12: Exception Handling and Recovery

For AI agents to operate reliably in diverse real-world environments, they must be able to manage unforeseen situations, errors, and malfunctions. Just as humans adapt to unexpected obstacles, intelligent agents need robust systems to detect problems, initiate recovery procedures, or at least ensure controlled failure. This essential requirement forms the basis of the Exception Handling and Recovery pattern.

This pattern focuses on developing exceptionally durable and resilient agents that can maintain uninterrupted functionality and operational integrity despite various difficulties and anomalies. It emphasizes the importance of both proactive preparation and reactive strategies to ensure continuous operation, even when facing challenges.

This adaptability is critical for agents to function successfully in complex and unpredictable settings, ultimately boosting their overall effectiveness and trustworthiness. The capacity to handle unexpected events ensures these AI systems are not only intelligent but also stable and reliable, which fosters greater confidence in their deployment and performance.

This pattern may sometimes be used with reflection. For example, if an initial attempt fails and raises an exception, a reflective process can analyze the failure and reattempt the task with a refined approach.

---

## Exception Handling and Recovery Pattern Overview

The Exception Handling and Recovery pattern addresses the need for AI agents to manage operational failures. This pattern involves anticipating potential issues, such as tool errors or service unavailability, and developing strategies to mitigate them.

### Key Components

**Error Detection**: This involves meticulously identifying operational issues as they arise:
- Invalid or malformed tool outputs
- API errors (404 Not Found, 500 Internal Server Error)
- Unusually long response times
- Incoherent and nonsensical responses
- Monitoring by other agents or specialized systems for proactive anomaly detection

**Error Handling**: Once an error is detected, a carefully thought-out response plan is essential:
- **Logging**: Recording error details for debugging
- **Retries**: Retrying the action, sometimes with adjusted parameters
- **Fallbacks**: Utilizing alternative strategies or methods
- **Graceful Degradation**: Maintaining partial functionality
- **Notification**: Alerting human operators or other agents

**Recovery**: This stage is about restoring the agent or system to a stable operational state:
- **State Rollback**: Reversing recent changes
- **Diagnosis**: Investigating the cause of the error
- **Self-Correction**: Adjusting the agent's plan, logic, or parameters
- **Escalation**: Delegating to a human operator or higher-level system

---

## Practical Applications & Use Cases

Exception Handling and Recovery is critical for any agent deployed in a real-world scenario:

- **Customer Service Chatbots**: If a chatbot tries to access a customer database and it's temporarily down, it should detect the error, inform the user, and potentially escalate.

- **Automated Financial Trading**: A trading bot encountering "insufficient funds" or "market closed" errors should log the error, not retry the same invalid trade, and notify the user.

- **Smart Home Automation**: An agent controlling smart lights that fails due to network issues should detect the failure, retry, and if unsuccessful, notify the user.

- **Data Processing Agents**: An agent processing a batch of documents that encounters a corrupted file should skip it, log the error, and continue processing other files.

- **Web Scraping Agents**: When encountering CAPTCHAs, changed website structures, or server errors, handle gracefully by pausing, using a proxy, or reporting failures.

- **Robotics and Manufacturing**: A robotic arm that fails to pick up a component should detect the failure via sensor feedback, attempt to readjust, retry, and if persistent, alert a human operator.

---

## Hands-On Code Example (ADK)

Exception handling and recovery are vital for system robustness. This example shows an agent's response to a failed tool call.

```python
from google.adk.agents import Agent, SequentialAgent

# Agent 1: Tries the primary tool
primary_handler = Agent(
    name="primary_handler",
    model="gemini-2.0-flash-exp",
    instruction="""
    Your job is to get precise location information.
    Use the get_precise_location_info tool with the user's provided address.
    """,
    tools=[get_precise_location_info]
)

# Agent 2: Acts as the fallback handler
fallback_handler = Agent(
    name="fallback_handler",
    model="gemini-2.0-flash-exp",
    instruction="""
    Check if the primary location lookup failed by looking at state["primary_location_failed"].
    - If it is True, extract the city from the user's original query and use the get_general_area_info tool.
    - If it is False, do nothing.
    """,
    tools=[get_general_area_info]
)

# Agent 3: Presents the final result
response_agent = Agent(
    name="response_agent",
    model="gemini-2.0-flash-exp",
    instruction="""
    Review the location information stored in state["location_result"].
    Present this information clearly and concisely to the user.
    If state["location_result"] does not exist or is empty, apologize that you could not retrieve the location.
    """,
    tools=[]
)

# The SequentialAgent ensures handlers run in order
robust_location_agent = SequentialAgent(
    name="robust_location_agent",
    sub_agents=[primary_handler, fallback_handler, response_agent]
)
```

This code defines a robust location retrieval system using SequentialAgent with three sub-agents:
1. **primary_handler**: Attempts to get precise location information
2. **fallback_handler**: Checks if primary lookup failed and uses alternative tool
3. **response_agent**: Presents the final result to the user

This structure allows for a layered approach to error handling and recovery.

---

## At a Glance

### What

AI agents operating in real-world environments inevitably encounter unforeseen situations, errors, and system malfunctions. These disruptions can range from tool failures and network issues to invalid data, threatening the agent's ability to complete tasks. Without a structured way to manage these problems, agents can be fragile, unreliable, and prone to complete failure.

### Why

The Exception Handling and Recovery pattern provides a standardized solution for building robust and resilient AI agents. It equips them with the agentic capability to anticipate, manage, and recover from operational failures. The pattern involves proactive error detection, reactive handling strategies (logging, retries, fallbacks), and recovery protocols (state rollback, self-correction, escalation). This systematic approach ensures agents can maintain operational integrity and function dependably in unpredictable settings.

### Rule of Thumb

Use this pattern for any AI agent deployed in a dynamic, real-world environment where system failures, tool errors, network issues, or unpredictable inputs are possible and operational reliability is a key requirement.

---

## Visual Summary

**Exception Handling pattern**: Detecting errors through validation and monitoring, handling them gracefully with logging/retry/fallback mechanisms, and recovering through self-correction or escalation.

---

## Key Takeaways

- **Exception Handling and Recovery** is essential for building robust and reliable Agents.
- This pattern involves **detecting errors**, **handling them gracefully**, and **implementing recovery strategies**.
- Error detection can involve validating tool outputs, checking API error codes, and using timeouts.
- Handling strategies include **logging, retries, fallbacks, graceful degradation, and notifications**.
- Recovery focuses on restoring stable operation through **diagnosis, self-correction, or escalation**.
- This pattern ensures agents can operate effectively even in unpredictable real-world environments.

---

## Conclusion

This chapter explored the Exception Handling and Recovery pattern, which is essential for developing robust and dependable AI agents. This pattern addresses how AI agents can identify and manage unexpected issues, implement appropriate responses, and recover to a stable operational state. The chapter discussed various aspects including error detection, error handling through mechanisms such as logging, retries, and fallbacks, and strategies to restore proper function. Practical applications were illustrated across several domains to demonstrate its relevance in handling real-world complexities and potential failures.

---

## References

1. McConnell, S. (2004). Code Complete (2nd ed.). Microsoft Press.
2. Shi, Y., Pei, H., Feng, L., Zhang, Y., & Yao, D. (2024). Towards Fault Tolerance in Multi-Agent Reinforcement Learning. arXiv preprint arXiv:2412.00534.
3. O'Neill, V. (2022). Improving Fault Tolerance and Reliability of Heterogeneous Multi-Agent IoT Systems Using Intelligence Transfer. Electronics, 11(17), 2724.
